use super::*;
use crate::geometry::Rect;
use crate::keys::Code;
use crate::labels::DEFAULT_ALPHABET;
use crate::session::{Activation, Refusal};
use crate::target::{ForeignText, Target};
use proptest::prelude::*;

const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);
const ESC: u32 = 27;
const TAB: u32 = 9;
const SHIFT: u32 = 160;
const CTRL: u32 = 162;
const ALT: u32 = 164;

/// A Windows that remembers what was asked, and sometimes says no.
#[derive(Default)]
struct Fake {
    hook_fails: bool,
    hooked: bool,
    drawn: bool,
    escape: bool,
    held: BTreeSet<u32>,
    pending: Vec<Turn>,
    clicks: Vec<(TargetId, Click)>,
    notices: Vec<Notice>,
    labels: Vec<(String, TargetId)>,
    /// What someone presses or lets go while the hook is being installed.
    meanwhile_down: Option<u32>,
    meanwhile_up: Option<u32>,
    window: usize,
    /// Someone used the keyboard or the mouse since the last click.
    touched: bool,
}

impl Platform for Fake {
    fn read(&mut self, turn: Turn, _: Scope, _: Purpose) {
        self.pending.push(turn);
    }
    fn abandon(&mut self) {}
    fn watch_escape(&mut self, on: bool) {
        self.escape = on;
    }
    fn foreground(&mut self) -> usize {
        self.window
    }
    fn hands_off(&mut self) -> bool {
        !self.touched
    }
    fn hook(&mut self) -> Result<(), Notice> {
        self.held.extend(self.meanwhile_down.take());
        if let Some(key) = self.meanwhile_up.take() {
            self.held.remove(&key);
        }
        self.hooked = !self.hook_fails;
        self.hooked
            .then_some(())
            .ok_or(Notice::Refused(Refusal::Elevated))
    }
    fn unhook(&mut self) {
        self.hooked = false;
    }
    fn held_keys(&mut self) -> Vec<u32> {
        self.held.iter().copied().collect()
    }
    fn meaning(&mut self, key: u32, _: u32, _: Modifiers) -> Meaning {
        let (code, text) = match key {
            SHIFT => return Meaning::Modifier(Modifier::Shift),
            CTRL => return Meaning::Modifier(Modifier::Ctrl),
            ALT => return Meaning::Modifier(Modifier::Alt),
            ESC => (Code::Escape, None),
            32 => (Code::Space, Some(' ')),
            9 => (Code::Tab, None),
            8 => (Code::Backspace, None),
            13 => (Code::Enter, None),
            0xBE => (Code::Other, Some('.')),
            letter => {
                let letter = char::from_u32(letter).unwrap().to_ascii_lowercase();
                (Code::Letter(letter), Some(letter))
            }
        };
        Meaning::Key { code, text }
    }
    fn draw(&mut self, view: &View<'_>) {
        self.drawn = true;
        if let View::Labels { entries, .. } = view {
            self.labels = entries.iter().map(|e| (e.label.clone(), e.target.id)).collect();
        }
    }
    fn clear(&mut self) {
        self.drawn = false;
    }
    fn click(&mut self, turn: Turn, target: TargetId, how: Click) {
        self.pending.push(turn);
        self.clicks.push((target, how));
    }
    fn click_at(&mut self, turn: Turn, _: Point, _: Click) {
        self.pending.push(turn);
    }
    fn scroll(&mut self, _: TargetId, _: Direction, _: Amount) {}
    fn tell(&mut self, notice: Notice) {
        self.notices.push(notice);
    }
}

fn front() -> Front<Fake> {
    let settings = Settings {
        alphabet: DEFAULT_ALPHABET.to_owned(),
        label_height: 20,
        label_padding: 5,
        letter_width: 9,
    };
    let screen = Screen {
        area: SCREEN,
        scale: 100,
    };
    Front::new(settings, vec![screen], Fake::default())
}

fn targets(count: u32) -> Vec<Target> {
    (0..count)
        .map(|i| Target {
            id: TargetId(i),
            rect: Rect::sized(60 + (i % 12) as i32 * 150, 40 + (i / 12) as i32 * 34, 90, 24),
            name: ForeignText::new("x"),
        })
        .collect()
}

fn open(front: &mut Front<Fake>, count: u32) {
    let what = Activation::Labels(Scope::ActiveWindow);
    front.handle(0, Event::Activate { what, screen: SCREEN });
    let turn = *front.platform.pending.last().unwrap();
    front.handle(
        40,
        Event::Found {
            turn,
            targets: targets(count),
            last: true,
        },
    );
}

#[test]
fn a_key_typed_right_after_the_label_reaches_the_app() {
    let mut f = front();
    open(&mut f, 3);
    assert!(f.key_down(50, u32::from('S'), 0));
    assert_eq!(f.platform.clicks, [(TargetId(0), Click::Left)]);
    // Still holding the S: that one stays ours, the next key does not.
    assert!(!f.key_down(60, u32::from('X'), 0));
    assert!(f.key_down(61, u32::from('S'), 0));
    assert!(f.key_up(62, u32::from('S')));
    assert!(!f.platform.hooked);
}

#[test]
fn holding_the_shortcut_does_not_change_the_click() {
    let mut f = front();
    f.platform.held.insert(ALT);
    open(&mut f, 3);
    assert!(f.key_down(50, ALT, 0), "its repeats would type below");
    f.key_down(51, u32::from('S'), 0);
    assert_eq!(f.platform.clicks, [(TargetId(0), Click::Left)]);
    assert!(!f.key_up(60, ALT), "the app that saw Alt down must see it up");
}

#[test]
fn the_shortcut_again_closes_the_labels() {
    const PERIOD: u32 = 0xBE;
    let shortcut = crate::config::Shortcut::parse("Alt+Period").unwrap();
    for alt_held_since in ["before", "after", "never"] {
        let mut f = front();
        f.set_shortcuts(&[None, Some(shortcut)]);
        if alt_held_since == "before" {
            f.platform.held.insert(ALT);
        }
        open(&mut f, 3);
        if alt_held_since == "after" {
            f.key_down(50, ALT, 0);
        }
        assert!(f.key_down(51, PERIOD, 0), "it opened them again");
        assert_eq!(f.platform.drawn, alt_held_since == "never");
    }
}

#[test]
fn holding_the_shortcut_does_not_close_what_it_opened() {
    const PERIOD: u32 = 0xBE;
    let mut f = front();
    f.set_shortcuts(&[crate::config::Shortcut::parse("Alt+Period")]);
    f.platform.held.extend([ALT, PERIOD]);
    open(&mut f, 3);
    assert!(f.key_down(50, PERIOD, 0));
    assert!(f.platform.drawn);
}

/// Before the labels there is no hook: only the system shortcut keeps Esc, and
/// its repeats, from the app below.
#[test]
fn an_esc_kept_down_while_reading_never_reaches_the_app() {
    let mut f = front();
    let what = Activation::Labels(Scope::ActiveWindow);
    f.handle(0, Event::Activate { what, screen: SCREEN });
    f.platform.held.insert(ESC);
    f.handle(20, Event::Key(Key::of(Code::Escape)));
    assert!(f.session.is_idle() && f.platform.escape, "its repeats go below");
    let due = f.deadline().unwrap();
    f.handle(due, Event::Tick);
    assert!(f.platform.escape, "still down");
    f.platform.held.clear();
    let due = f.deadline().unwrap();
    f.handle(due, Event::Tick);
    assert!(!f.platform.escape && f.deadline().is_none());
}

#[test]
fn a_shift_let_go_before_the_letter_does_not_count() {
    let mut f = front();
    open(&mut f, 3);
    f.key_down(50, SHIFT, 0);
    f.key_up(51, SHIFT);
    f.key_down(52, u32::from('S'), 0);
    assert_eq!(f.platform.clicks, [(TargetId(0), Click::Left)]);
}

#[test]
fn a_fresh_shift_makes_it_a_right_click() {
    let mut f = front();
    open(&mut f, 3);
    assert!(f.key_down(50, SHIFT, 0));
    f.key_down(51, u32::from('S'), 0);
    assert_eq!(f.platform.clicks, [(TargetId(0), Click::Right)]);
    assert!(f.key_up(52, SHIFT));
}

#[test]
fn without_a_keyboard_there_are_no_labels() {
    let mut f = front();
    f.platform.hook_fails = true;
    open(&mut f, 3);
    assert!(!f.platform.drawn && f.is_idle());
    assert_eq!(f.platform.notices, [Notice::Refused(Refusal::Elevated)]);
}

#[test]
fn a_modifier_kept_down_counts_for_every_click_in_a_row() {
    for (held, how) in [(CTRL, Click::Middle), (SHIFT, Click::Right)] {
        // Until the hook has to go. After that, nothing is clicked: see
        // `the_hook_does_not_wait_for_the_next_letters_longer_than_it_may`.
        for wait in [200, TAIL_LIMIT_MS - 30] {
            let mut f = front();
            open(&mut f, 3);
            f.key_down(50, 9, 0);
            f.key_up(51, 9);
            f.key_down(60, held, 0);
            f.key_down(70, u32::from('S'), 0);
            f.key_up(80, u32::from('S'));
            let turn = *f.platform.pending.last().unwrap();
            f.handle(90, Event::Clicked { turn });
            while let Some(due) = f.deadline().filter(|&due| due < 90 + wait) {
                f.handle(due, Event::Tick);
            }
            let turn = *f.platform.pending.last().unwrap();
            let (targets, last) = (targets(3), true);
            f.handle(90 + wait, Event::Found { turn, targets, last });
            f.key_down(3000, u32::from('S'), 0);
            assert_eq!(f.platform.clicks, [(TargetId(0), how); 2], "after {wait} ms");
            assert!(f.key_up(3010, held), "the app below never saw it go down");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: crate::test_cases(), ..Default::default() })]

    /// Properties 3, 4, 5, 6 and 7, from the physical keyboard to the app below.
    #[test]
    fn the_keyboard_is_borrowed_and_given_back(
        steps in prop::collection::vec((0u8..24, any::<u32>(), 0u64..700), 1..80)
    ) {
        let mut f = front();
        let mut now = 0;
        // Keys the app below believes are down.
        let mut below = BTreeSet::new();
        let physical = [ESC, SHIFT, CTRL, ALT, 32, 9, 8, 13, 'S' as u32, 'A' as u32, 'D' as u32, 'M' as u32];
        for (kind, a, wait) in steps {
            now += wait;
            // Windows delivers the tick when it is due, not when we remember.
            while let Some(due) = f.deadline().filter(|&due| due <= now) {
                f.handle(due, Event::Tick);
                prop_assert!(f.deadline().is_none_or(|next| next > due), "a tick that solves nothing");
            }
            let turn = f.platform.pending.last().copied().unwrap_or_default();
            match kind {
                0 | 1 => {
                    let what = [
                        Activation::Labels(Scope::ActiveWindow),
                        Activation::Search,
                        Activation::Grid,
                        Activation::Scroll,
                    ][a as usize % 4];
                    f.handle(now, Event::Activate { what, screen: SCREEN });
                }
                2..=4 => f.handle(now, Event::Found { turn, targets: targets(a % 40), last: a % 3 > 0 }),
                5 => f.handle(now, Event::Clicked { turn }),
                11 => f.handle(now, Event::MenuOpened { turn }),
                6 => f.handle(now, Event::ClickRefused { turn, why: Refusal::Gone }),
                7 => f.handle(now, Event::ScreenChanged),
                8 => f.platform.hook_fails = a % 4 == 0,
                9 => f.handle(now, Event::Stop),
                10 => {
                    // Another desktop: whatever comes up there, nobody sees.
                    f.lose_track(now);
                    f.platform.held.clear();
                    below.clear();
                    prop_assert!(!f.hooked && f.modifiers.is_empty());
                }
                _ => {
                    let key = physical[a as usize % physical.len()];
                    let showing = f.session.is_showing();
                    // Esc is ours too while labels are on their way.
                    let cancels = key == ESC && !f.session.is_idle();
                    if f.platform.held.contains(&key) && a % 5 > 0 {
                        // The hook sees it before the key state changes.
                        let swallowed = f.platform.hooked && f.key_up(now, key);
                        f.platform.held.remove(&key);
                        prop_assert!(!swallowed || !below.contains(&key), "stuck key");
                        if !swallowed {
                            below.remove(&key);
                        }
                    } else {
                        let new = !f.platform.held.contains(&key);
                        let swallowed = f.platform.hooked && f.key_down(now, key, 0);
                        f.platform.held.insert(key);
                        prop_assert!(swallowed || !showing, "a key leaked");
                        prop_assert!(!swallowed || showing || cancels || !new, "a key was stolen");
                        if !swallowed {
                            below.insert(key);
                        }
                        if key == ESC && (showing || (cancels && swallowed && new)) {
                            prop_assert!(f.session.is_idle(), "Esc did not cancel");
                        }
                    }
                }
            }
            prop_assert_eq!(f.platform.drawn, f.session.is_showing());
            let tail = f.escape_tail.is_some();
            prop_assert_eq!(f.platform.escape, !f.session.is_idle() || tail);
            prop_assert!(!tail || f.deadline().is_some(), "Esc is never given back");
            prop_assert_eq!(f.platform.hooked, f.hooked);
            prop_assert!(f.hooked || !f.session.is_showing(), "labels without a keyboard");
            prop_assert!(!f.hooked || f.session.is_showing() || f.hook_ends.is_some_and(|end| now < end), "endless hook");
        }
        f.handle(now, Event::Stop);
        while let Some(due) = f.deadline() {
            f.handle(due, Event::Tick);
        }
        prop_assert!(f.is_idle() && !f.platform.hooked && !f.platform.escape);
    }
}

/// Windows takes a moment to install the hook, and people keep typing.
#[test]
fn a_key_that_changes_while_the_hook_is_installed_is_not_taken_for_ours() {
    // Down before the hook was there: the app below saw it, and sees it go up.
    let mut f = front();
    f.platform.meanwhile_down = Some(CTRL);
    open(&mut f, 3);
    f.key_down(50, CTRL, 0);
    assert!(!f.key_up(60, CTRL), "Ctrl stays stuck below");

    // A letter still being typed does not choose anything when it repeats.
    let mut f = front();
    f.platform.meanwhile_down = Some(u32::from('S'));
    open(&mut f, 3);
    f.key_down(50, u32::from('S'), 0);
    assert_eq!(f.platform.clicks, []);
    assert!(!f.key_up(60, u32::from('S')));

    // The Alt of the shortcut came up: the next one is a new one.
    let mut f = front();
    f.platform.held.insert(ALT);
    f.platform.meanwhile_up = Some(ALT);
    open(&mut f, 3);
    f.key_down(50, ALT, 0);
    f.key_down(60, u32::from('S'), 0);
    assert_eq!(f.platform.clicks, [(TargetId(0), Click::Double)]);
}

#[test]
fn labels_do_not_stay_over_another_window_that_came_just_before_them() {
    let mut f = front();
    f.platform.window = 1;
    f.activate(0, Activation::Labels(Scope::ActiveWindow), SCREEN);
    let turn = *f.platform.pending.last().unwrap();
    // It is in front already, and Windows tells us a little later.
    f.platform.window = 2;
    let found = |turn, count| Event::Found {
        turn,
        targets: targets(count),
        last: true,
    };
    f.handle(40, found(turn, 3));
    f.foreground_changed(41, false);
    assert!(!f.platform.drawn && !f.platform.hooked);
}

#[test]
fn a_window_that_was_read_does_not_close_its_own_labels() {
    let mut f = front();
    f.platform.window = 1;
    f.activate(0, Activation::Grid, SCREEN);
    f.foreground_changed(10, false);
    assert!(f.platform.drawn);
    f.platform.window = 2;
    f.foreground_changed(20, false);
    assert!(!f.platform.drawn);
}

#[test]
fn an_excluded_program_that_comes_to_the_front_is_not_read() {
    let mut f = front();
    f.platform.window = 1;
    f.activate(0, Activation::Labels(Scope::ActiveWindow), SCREEN);
    f.platform.window = 2;
    let asked = f.platform.pending.len();
    f.foreground_changed(20, true);
    assert_eq!(f.platform.pending.len(), asked);
    assert!(f.is_idle());
}

#[test]
fn a_key_for_the_menu_while_it_is_read_leaves_the_menu_alone() {
    for touched in [false, true] {
        let mut f = front();
        open(&mut f, 3);
        f.key_down(50, u32::from('S'), 0);
        f.key_up(60, u32::from('S'));
        let turn = *f.platform.pending.last().unwrap();
        f.handle(70, Event::Clicked { turn });
        f.handle(200, Event::MenuOpened { turn });
        let turn = *f.platform.pending.last().unwrap();
        f.platform.touched = touched;
        f.handle(
            260,
            Event::Found {
                turn,
                targets: targets(3),
                last: true,
            },
        );
        assert_eq!(f.platform.drawn && f.platform.hooked, !touched);
    }
}

/// Tab, and then a middle click: Ctrl stays down while the next letters come.
fn after_a_middle_click_in_a_row() -> Front<Fake> {
    let mut f = front();
    open(&mut f, 3);
    f.key_down(50, TAB, 0);
    f.key_up(51, TAB);
    f.key_down(60, CTRL, 0);
    f.key_down(70, u32::from('S'), 0);
    f.key_up(80, u32::from('S'));
    let turn = *f.platform.pending.last().unwrap();
    f.handle(700, Event::Clicked { turn });
    f
}

#[test]
fn the_hook_does_not_wait_for_the_next_letters_longer_than_it_may() {
    let mut f = after_a_middle_click_in_a_row();
    assert!(f.platform.hooked);
    let end = 70 + TAIL_LIMIT_MS;
    assert_eq!(f.deadline(), Some(end));
    f.handle(end, Event::Tick);
    assert!(!f.platform.hooked && f.is_idle());
    // Letters now would be for a click without Ctrl.
    let turn = *f.platform.pending.last().unwrap();
    f.handle(
        end + 10,
        Event::Found {
            turn,
            targets: targets(3),
            last: true,
        },
    );
    assert!(!f.platform.drawn && !f.platform.hooked);
    assert_eq!(f.platform.notices, [Notice::AppNotAnswering]);
}

#[test]
fn escape_cancels_between_two_clicks_with_ctrl_down() {
    let mut f = after_a_middle_click_in_a_row();
    assert!(f.key_down(800, ESC, 0));
    assert!(f.session.is_idle());
    assert!(f.key_up(810, ESC));
    f.key_up(820, CTRL);
    assert!(f.is_idle());
    // Any other key is for the program below.
    let mut f = after_a_middle_click_in_a_row();
    assert!(!f.key_down(800, u32::from('X'), 0));
}
