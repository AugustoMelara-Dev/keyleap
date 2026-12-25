//! Ties the session to the keyboard and to everything Windows does for it.
//!
//! All of it runs on one thread: the last letter closes the labels and frees
//! the keyboard before the next key is even looked at.

use std::collections::BTreeSet;

use crate::capture::{Capture, TAIL_LIMIT_MS, Verdict};
use crate::config::Shortcut;
use crate::geometry::{Point, Rect, Screen};
use crate::keys::{Code, Key, Meaning, Modifier, Modifiers};
use crate::session::{
    Activation, Amount, Click, Direction, Effect, Event, Notice, Purpose, Scope, Session, Settings, Turn,
    View,
};
use crate::target::TargetId;

/// The world outside. Nothing here may block: readings and clicks happen
/// elsewhere and answer with an `Event`.
pub trait Platform {
    fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose);
    /// Forget what was read and whatever is in progress. A click not yet sent must
    /// never be sent after this returns.
    fn abandon(&mut self);
    /// `Esc` as a system shortcut. While the hook works it never gets that far.
    fn watch_escape(&mut self, on: bool);
    /// Which window is in front right now.
    fn foreground(&mut self) -> usize;
    /// Whether nobody has used the keyboard or the mouse since the last click.
    fn hands_off(&mut self) -> bool;
    /// Installs the keyboard hook anew. Says why when keys would not reach it.
    fn hook(&mut self) -> Result<(), Notice>;
    fn unhook(&mut self);
    /// Physical keys held right now, as their hook codes.
    fn held_keys(&mut self) -> Vec<u32>;
    fn meaning(&mut self, key: u32, scan: u32, modifiers: Modifiers) -> Meaning;
    fn draw(&mut self, view: &View<'_>);
    fn clear(&mut self);
    fn click(&mut self, turn: Turn, target: TargetId, how: Click);
    fn click_at(&mut self, turn: Turn, point: Point, how: Click);
    fn scroll(&mut self, target: TargetId, direction: Direction, amount: Amount);
    fn tell(&mut self, notice: Notice);
}

const ESCAPE: u32 = 0x1B;
/// How often to look whether Esc is still down.
const ESCAPE_CHECK_MS: u64 = 30;

/// `Esc` cancelled before the hook was there, and is still down.
struct EscapeTail {
    next_look: u64,
    limit: u64,
}

pub struct Front<P> {
    session: Session,
    capture: Capture,
    hooked: bool,
    /// When the hook has to go even if a key never came up.
    hook_ends: Option<u64>,
    escape_tail: Option<EscapeTail>,
    /// Modifier keys pressed since labels appeared.
    modifiers: BTreeSet<(u32, u8)>,
    shortcuts: Vec<Shortcut>,
    /// The window that labels are for.
    window: usize,
    pub platform: P,
}

impl<P: Platform> Front<P> {
    pub fn new(settings: Settings, screens: Vec<Screen>, platform: P) -> Self {
        Front {
            session: Session::new(settings, screens),
            capture: Capture::default(),
            hooked: false,
            hook_ends: None,
            escape_tail: None,
            modifiers: BTreeSet::new(),
            shortcuts: Vec::new(),
            window: 0,
            platform,
        }
    }

    pub fn configure(&mut self, settings: Settings, screens: Vec<Screen>) {
        self.session.configure(settings, screens);
    }

    /// While labels show, any of these closes them.
    pub fn set_shortcuts(&mut self, shortcuts: &[Option<Shortcut>]) {
        self.shortcuts = shortcuts.iter().flatten().copied().collect();
    }

    pub fn view(&self) -> View<'_> {
        self.session.view()
    }

    pub fn is_idle(&self) -> bool {
        self.session.is_idle() && !self.hooked
    }

    /// When `Event::Tick` has to arrive, if nothing else does before.
    pub fn deadline(&self) -> Option<u64> {
        let look = self.escape_tail.as_ref().map(|tail| tail.next_look);
        let all = [self.session.deadline(), self.hook_ends, look];
        all.into_iter().flatten().min()
    }

    pub fn activate(&mut self, now: u64, what: Activation, screen: Rect) {
        self.window = self.platform.foreground();
        self.handle(now, Event::Activate { what, screen });
    }

    /// Windows says so a little late, sometimes with labels already on screen.
    /// `excluded`: the person wants us out of the way there.
    pub fn foreground_changed(&mut self, now: u64, excluded: bool) {
        let window = self.platform.foreground();
        let changed = std::mem::replace(&mut self.window, window) != window;
        if excluded {
            self.handle(now, Event::Stop);
        } else if changed {
            self.handle(now, Event::ScreenChanged);
        }
    }

    pub fn handle(&mut self, now: u64, event: Event) {
        // A menu gets letters without asking. Someone who is already moving
        // through it needs the keyboard more.
        let menu = matches!(event, Event::Found { .. }) && self.session.reads_a_menu();
        let event = if menu && !self.platform.hands_off() {
            Event::Stop
        } else {
            event
        };
        let effects = self.session.handle(now, event);
        self.apply(now, effects);
        if self.waits_with_a_modifier() && self.hook_ends.is_some_and(|end| now >= end) {
            // The next letters would come without the Ctrl that is still down,
            // and be for another click. Better none.
            let undo = self.session.handle(u64::MAX, Event::Tick);
            self.apply(now, undo);
        }
        self.release_hook(now);
        self.release_escape(now);
    }

    /// Called from the hook. True when the app below must not see the key.
    pub fn key_down(&mut self, now: u64, key: u32, scan: u32) -> bool {
        let verdict = self.capture.key_down(key, now);
        let Verdict::Swallow { fresh } = verdict else {
            if key == ESCAPE && self.waits_with_a_modifier() && self.capture.take(key) {
                // With Ctrl down it is not the shortcut that `watch_escape` has.
                self.handle(now, Event::Key(Key::of(Code::Escape)));
                return true;
            }
            self.release_hook(now);
            return false;
        };
        if !self.capture.is_active() {
            return true;
        }
        match self.platform.meaning(key, scan, self.held_modifiers()) {
            Meaning::Modifier(modifier) => {
                if fresh {
                    self.modifiers.insert((key, modifier as u8));
                }
            }
            Meaning::Key { .. } if fresh && self.is_shortcut(key) => {
                self.handle(now, Event::Key(Key::of(Code::Escape)));
            }
            Meaning::Key { code, text } => {
                let key = Key {
                    code,
                    text,
                    modifiers: self.held_modifiers(),
                    repeat: !fresh,
                };
                self.handle(now, Event::Key(key));
            }
        }
        true
    }

    /// Called from the hook. True when the app below must not see it.
    pub fn key_up(&mut self, now: u64, key: u32) -> bool {
        self.modifiers.retain(|&(held, _)| held != key);
        let swallow = self.capture.key_up(key) != Verdict::Pass;
        self.release_hook(now);
        swallow
    }

    fn is_shortcut(&self, key: u32) -> bool {
        let holds = |code| self.capture.holds(code);
        self.shortcuts.iter().any(|s| s.is_pressed(key, holds))
    }

    fn held_modifiers(&self) -> Modifiers {
        let held = |m: Modifier| self.modifiers.iter().any(|&(_, kind)| kind == m as u8);
        Modifiers {
            shift: held(Modifier::Shift),
            ctrl: held(Modifier::Ctrl),
            alt: held(Modifier::Alt),
        }
    }

    /// Between two clicks in a row with Ctrl or Shift kept down. Without the
    /// hook nobody would tell us that it is still there, or that it went up.
    /// It ends with `hook_ends`.
    fn waits_with_a_modifier(&self) -> bool {
        !self.modifiers.is_empty() && self.session.deadline().is_some()
    }

    /// Keys may have come up where no hook sees them, like the screen that asks
    /// for the password.
    pub fn lose_track(&mut self, now: u64) {
        self.handle(now, Event::Stop);
        if self.escape_tail.take().is_some() {
            self.platform.watch_escape(false);
        }
        self.modifiers.clear();
        self.capture.forget();
        self.release_hook(now);
    }

    fn release_hook(&mut self, now: u64) {
        if self.hooked && self.capture.is_idle(now) && !self.waits_with_a_modifier() {
            self.hooked = false;
            self.hook_ends = None;
            self.capture.forget();
            self.modifiers.clear();
            self.platform.unhook();
        }
    }

    fn release_escape(&mut self, now: u64) {
        let Some(tail) = &mut self.escape_tail else {
            return;
        };
        if now < tail.next_look {
            return;
        }
        if now < tail.limit && self.platform.held_keys().contains(&ESCAPE) {
            tail.next_look = now + ESCAPE_CHECK_MS;
        } else {
            self.escape_tail = None;
            self.platform.watch_escape(false);
        }
    }

    fn apply(&mut self, now: u64, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Capture(true) => {
                    self.hook_ends = None;
                    let hooked = self.platform.hook();
                    // After the hook: what changes from here on waits for this
                    // thread, so no key falls in between.
                    let held = self.platform.held_keys();
                    self.capture.start(held);
                    self.hooked = hooked.is_ok();
                    if let Err(why) = hooked {
                        // Never labels on screen with a keyboard that types below.
                        self.capture.stop(now);
                        self.capture.forget();
                        self.modifiers.clear();
                        self.platform.unhook();
                        let undo = self.session.handle(now, Event::CaptureLost(why));
                        self.apply(now, undo);
                        return;
                    }
                }
                Effect::Capture(false) => {
                    self.capture.stop(now);
                    self.hook_ends = self.hooked.then_some(now + TAIL_LIMIT_MS);
                }
                Effect::Read { turn, scope, purpose } => {
                    self.window = self.platform.foreground();
                    self.platform.read(turn, scope, purpose);
                }
                Effect::Abandon => self.platform.abandon(),
                Effect::WatchEscape(false) if self.platform.held_keys().contains(&ESCAPE) => {
                    self.escape_tail = Some(EscapeTail {
                        next_look: now + ESCAPE_CHECK_MS,
                        limit: now + TAIL_LIMIT_MS,
                    });
                }
                Effect::WatchEscape(on) => {
                    self.escape_tail = None;
                    self.platform.watch_escape(on);
                }
                Effect::Draw => self.platform.draw(&self.session.view()),
                Effect::Clear => self.platform.clear(),
                Effect::Click { turn, target, how } => self.platform.click(turn, target, how),
                Effect::ClickAt { turn, point, how } => self.platform.click_at(turn, point, how),
                Effect::Scroll {
                    target,
                    direction,
                    amount,
                } => self.platform.scroll(target, direction, amount),
                Effect::Tell(notice) => self.platform.tell(notice),
            }
        }
    }
}

#[cfg(test)]
mod tests;
