//! Ties the session to the keyboard and to everything Windows does for it.
//!
//! All of it runs on one thread: the last letter closes the labels and frees
//! the keyboard before the next key is even looked at.

use std::collections::BTreeSet;

use crate::capture::{Capture, TAIL_LIMIT_MS, Verdict};
use crate::config::Shortcut;
use crate::geometry::{Point, Screen};
use crate::keys::{Code, Key, Meaning, Modifier, Modifiers};
use crate::session::{
    Amount, Click, Direction, Effect, Event, Notice, Purpose, Scope, Session, Settings, Turn, View,
};
use crate::target::TargetId;

/// The world outside. Nothing here may block: readings and clicks happen
/// elsewhere and answer with an `Event`.
pub trait Platform {
    fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose);
    /// Forget what was read and whatever is in progress. A click not yet sent must
    /// never be sent after this returns.
    fn abandon(&mut self);
    /// `Esc` as a system shortcut, for when there is nothing on screen yet.
    fn watch_escape(&mut self, on: bool);
    /// Installs the keyboard hook anew, or removes it. False when it is not in
    /// place afterwards.
    fn hook(&mut self, on: bool) -> bool;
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

pub struct Front<P> {
    session: Session,
    capture: Capture,
    hooked: bool,
    /// When the hook has to go even if a key never came up.
    hook_ends: Option<u64>,
    /// Modifier keys pressed since labels appeared.
    modifiers: BTreeSet<(u32, u8)>,
    shortcuts: Vec<Shortcut>,
    pub platform: P,
}

impl<P: Platform> Front<P> {
    pub fn new(settings: Settings, screens: Vec<Screen>, platform: P) -> Self {
        Front {
            session: Session::new(settings, screens),
            capture: Capture::default(),
            hooked: false,
            hook_ends: None,
            modifiers: BTreeSet::new(),
            shortcuts: Vec::new(),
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
        [self.session.deadline(), self.hook_ends]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn handle(&mut self, now: u64, event: Event) {
        let effects = self.session.handle(now, event);
        self.apply(now, effects);
        self.release_hook(now);
    }

    /// Called from the hook. True when the app below must not see the key.
    pub fn key_down(&mut self, now: u64, key: u32, scan: u32) -> bool {
        let verdict = self.capture.key_down(key, now);
        let Verdict::Swallow { fresh } = verdict else {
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

    fn release_hook(&mut self, now: u64) {
        if self.hooked && self.capture.is_idle(now) {
            self.hooked = false;
            self.hook_ends = None;
            self.capture.forget();
            self.platform.hook(false);
        }
    }

    fn apply(&mut self, now: u64, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Capture(true) => {
                    let held = self.platform.held_keys();
                    self.modifiers.clear();
                    self.hook_ends = None;
                    self.capture.start(held);
                    self.hooked = self.platform.hook(true);
                    if !self.hooked {
                        // Never labels on screen with a keyboard that types below.
                        self.capture.stop(now);
                        self.capture.forget();
                        let undo = self.session.handle(now, Event::CaptureLost);
                        self.apply(now, undo);
                        return;
                    }
                }
                Effect::Capture(false) => {
                    self.capture.stop(now);
                    self.modifiers.clear();
                    self.hook_ends = self.hooked.then_some(now + TAIL_LIMIT_MS);
                }
                Effect::Read { turn, scope, purpose } => self.platform.read(turn, scope, purpose),
                Effect::Abandon => self.platform.abandon(),
                Effect::WatchEscape(on) => self.platform.watch_escape(on),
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
