use super::*;
use crate::geometry::{Rect, Screen};
use crate::keys::{Code, Key, Modifiers};
use crate::labels::DEFAULT_ALPHABET;
use crate::target::ForeignText;
use proptest::prelude::*;

const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);

fn session() -> Session {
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
    Session::new(settings, vec![screen])
}

fn targets(from: u32, count: u32) -> Vec<Target> {
    (from..from + count)
        .map(|i| Target {
            id: TargetId(i),
            rect: Rect::sized(60 + (i % 12) as i32 * 150, 40 + (i / 12) as i32 * 34, 90, 24),
            name: ForeignText::new(format!("Botón {i}")),
        })
        .collect()
}

const LABELS: Activation = Activation::Labels(Scope::ActiveWindow);

/// Opens labels over `count` elements.
fn open(count: u32) -> Session {
    let mut s = session();
    s.handle(
        0,
        Event::Activate {
            what: LABELS,
            screen: SCREEN,
        },
    );
    let turn = s.turn;
    s.handle(
        50,
        Event::Found {
            turn,
            targets: targets(0, count),
            last: true,
        },
    );
    s
}

fn labels(s: &Session) -> Vec<(String, TargetId)> {
    match s.view() {
        View::Labels { entries, .. } | View::Search { entries, .. } => {
            entries.iter().map(|e| (e.label.clone(), e.target.id)).collect()
        }
        _ => Vec::new(),
    }
}

fn press(s: &mut Session, letter: char) -> Vec<Effect> {
    s.handle(100, Event::Key(Key::letter(letter)))
}

#[test]
fn typing_a_label_clicks_its_element_and_frees_the_keyboard_first() {
    let mut s = open(40);
    let (label, id) = labels(&s)[30].clone();
    let mut last = Vec::new();
    for letter in label.chars() {
        last = press(&mut s, letter);
    }
    assert_eq!(
        last,
        [
            Effect::Capture(false),
            Effect::Clear,
            Effect::Click {
                turn: s.turn,
                target: id,
                how: Click::Left
            },
        ]
    );
    let turn = s.turn;
    assert!(
        s.handle(120, Event::Clicked { turn })
            .contains(&Effect::WatchEscape(false))
    );
    assert!(s.is_idle());
}

#[test]
fn shift_on_the_last_letter_is_a_right_click() {
    let mut s = open(3);
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    let effects = s.handle(100, Event::Key(Key::letter('s').with(shift)));
    assert!(matches!(
        effects.last(),
        Some(Effect::Click {
            how: Click::Right,
            ..
        })
    ));
}

#[test]
fn a_letter_that_leads_nowhere_changes_nothing() {
    let mut s = open(3);
    assert!(press(&mut s, 'z').is_empty());
    assert!(matches!(s.view(), View::Labels { typed: "", .. }));
}

#[test]
fn a_late_batch_does_not_rename_what_is_on_screen() {
    let mut s = session();
    s.handle(
        0,
        Event::Activate {
            what: LABELS,
            screen: SCREEN,
        },
    );
    let turn = s.turn;
    s.handle(
        30,
        Event::Found {
            turn,
            targets: targets(0, 15),
            last: false,
        },
    );
    let before = labels(&s);
    s.handle(
        900,
        Event::Found {
            turn,
            targets: targets(0, 200),
            last: true,
        },
    );
    let after = labels(&s);
    assert_eq!(after.len(), 200);
    assert_eq!(after[..15], before[..]);
}

#[test]
fn a_silent_app_is_given_up_on() {
    let mut s = session();
    s.handle(
        0,
        Event::Activate {
            what: LABELS,
            screen: SCREEN,
        },
    );
    assert_eq!(s.deadline(), Some(READ_LIMIT_MS));
    let effects = s.handle(READ_LIMIT_MS, Event::Tick);
    assert!(effects.contains(&Effect::Tell(Notice::AppNotAnswering)));
    assert!(s.is_idle());
}

#[test]
fn a_refused_click_says_why() {
    let mut s = open(3);
    press(&mut s, 's');
    let turn = s.turn;
    let effects = s.handle(
        110,
        Event::ClickRefused {
            turn,
            why: Refusal::Covered,
        },
    );
    assert!(effects.contains(&Effect::Tell(Notice::Refused(Refusal::Covered))));
}

#[test]
fn keep_going_reads_again_after_each_click() {
    let mut s = open(3);
    s.handle(90, Event::Key(Key::of(Code::Tab)));
    press(&mut s, 's');
    let turn = s.turn;
    let effects = s.handle(110, Event::Clicked { turn });
    assert!(matches!(effects[..], [Effect::Read { .. }]));
    let turn = s.turn;
    s.handle(
        150,
        Event::Found {
            turn,
            targets: targets(0, 3),
            last: true,
        },
    );
    assert!(matches!(s.view(), View::Labels { keep_going: true, .. }));
}

#[test]
fn keep_going_follows_a_click_that_opened_another_window() {
    let mut s = open(3);
    s.handle(90, Event::Key(Key::of(Code::Tab)));
    press(&mut s, 's');
    let turn = s.turn;
    s.handle(110, Event::Clicked { turn });
    assert!(matches!(
        s.handle(120, Event::ScreenChanged)[..],
        [Effect::Read { .. }]
    ));
    let turn = s.turn;
    let found = Event::Found {
        turn,
        targets: targets(0, 3),
        last: true,
    };
    s.handle(150, found);
    let effects = s.handle(400, Event::ScreenChanged);
    assert!(effects.contains(&Effect::Capture(false)));
    assert!(matches!(effects.last(), Some(Effect::Read { .. })));
}

#[test]
fn a_window_that_comes_to_the_front_meanwhile_is_read_instead() {
    for what in [
        Activation::Search,
        Activation::Scroll,
        Activation::Labels(Scope::Everything),
    ] {
        let mut s = session();
        let asked = s.handle(0, Event::Activate { what, screen: SCREEN });
        let read = |effects: &[Effect]| {
            let mut all = effects.iter();
            all.find_map(|e| match e {
                Effect::Read { scope, purpose, .. } => Some((*scope, *purpose)),
                _ => None,
            })
        };
        let again = s.handle(40, Event::ScreenChanged);
        assert_eq!(
            read(&again),
            read(&asked),
            "nothing happened and nothing said why"
        );
        assert!(read(&again).is_some());
        // The time to answer is still the one that the person is waiting for.
        assert_eq!(s.deadline(), Some(READ_LIMIT_MS));
        let (turn, last) = (s.turn, true);
        s.handle(
            90,
            Event::Found {
                turn,
                targets: targets(0, 3),
                last,
            },
        );
        assert_eq!(
            matches!(s.view(), View::Search { .. }),
            what == Activation::Search
        );
    }
}

#[test]
fn labels_that_go_because_the_window_moved_say_so() {
    let mut s = open(3);
    let effects = s.handle(90, Event::WindowMoved);
    assert!(s.is_idle());
    assert!(effects.contains(&Effect::Tell(Notice::Refused(Refusal::Moved))));
}

#[test]
fn labels_grow_with_the_scale_of_their_screen() {
    let settings = session().settings;
    assert_eq!(settings.label_size(2, 100), (28, 20));
    assert_eq!(settings.label_size(2, 200), (56, 40));
}

#[test]
fn searching_by_name_clicks_the_selected_match() {
    let mut s = open(30);
    s.handle(60, Event::Key(Key::of(Code::Space)));
    for c in "boton 2".chars() {
        s.handle(
            70,
            Event::Key(Key {
                text: Some(c),
                ..Key::of(Code::Other)
            }),
        );
    }
    let View::Search { query, .. } = s.view() else {
        panic!("not searching")
    };
    assert_eq!(query.matches.len(), 12);
    s.handle(80, Event::Key(Key::of(Code::Down)));
    let effects = s.handle(90, Event::Key(Key::of(Code::Enter)));
    assert!(matches!(
        effects.last(),
        Some(Effect::Click {
            target: TargetId(20),
            ..
        })
    ));
}

#[test]
fn a_single_panel_scrolls_without_asking_which() {
    let mut s = session();
    s.handle(
        0,
        Event::Activate {
            what: Activation::Scroll,
            screen: SCREEN,
        },
    );
    let turn = s.turn;
    s.handle(
        20,
        Event::Found {
            turn,
            targets: targets(7, 1),
            last: true,
        },
    );
    let mut held = Key::letter('j');
    held.repeat = true;
    let expected = Effect::Scroll {
        target: TargetId(7),
        direction: Direction::Down,
        amount: Amount::Line,
    };
    assert_eq!(s.handle(30, Event::Key(held)), [expected]);
}

fn named(id: u32, name: &str) -> Target {
    Target {
        name: ForeignText::new(name),
        ..targets(id, 1).remove(0)
    }
}

/// Opens the search over a reading that has not finished.
fn searching(names: &[&str]) -> Session {
    let mut s = session();
    let what = Activation::Search;
    s.handle(0, Event::Activate { what, screen: SCREEN });
    let targets = (0..).zip(names).map(|(id, name)| named(id, name)).collect();
    let turn = s.turn;
    let last = false;
    s.handle(30, Event::Found { turn, targets, last });
    s
}

fn write(s: &mut Session, text: &str) {
    for letter in text.chars() {
        press(s, letter);
    }
}

fn clicked(effects: &[Effect]) -> Option<TargetId> {
    effects.iter().find_map(|effect| match effect {
        Effect::Click { target, .. } => Some(*target),
        _ => None,
    })
}

#[test]
fn a_late_batch_does_not_change_what_enter_clicks() {
    // Nothing new, something that matches better, something unrelated.
    for late in [vec![], vec![named(7, "Delete")], vec![named(7, "Other")]] {
        for downs in [0, 1] {
            let mut s = searching(&["To delete", "Not delete"]);
            write(&mut s, "delete");
            for _ in 0..downs {
                s.handle(60, Event::Key(Key::of(Code::Down)));
            }
            let turn = s.turn;
            let last = late.is_empty();
            let targets = late.clone();
            s.handle(70, Event::Found { turn, targets, last });
            let effects = s.handle(71, Event::Key(Key::of(Code::Enter)));
            assert_eq!(clicked(&effects), Some(TargetId(downs)));
        }
    }
}

#[test]
fn enter_does_nothing_while_no_element_is_marked() {
    for text in ["", " ", "\u{301}"] {
        let mut s = searching(&["Delete all", "Open"]);
        for typed in text.chars() {
            let key = Key {
                text: Some(typed),
                ..Key::of(Code::Other)
            };
            s.handle(50, Event::Key(key));
        }
        s.handle(60, Event::Key(Key::of(Code::Down)));
        let effects = s.handle(61, Event::Key(Key::of(Code::Enter)));
        assert_eq!(clicked(&effects), None, "{text:?}");
    }
}

#[test]
fn a_panel_past_the_edge_still_says_that_it_has_the_keyboard() {
    let mut s = session();
    let what = Activation::Scroll;
    s.handle(0, Event::Activate { what, screen: SCREEN });
    let targets = vec![Target {
        rect: Rect::new(1200, 100, 2700, 900),
        ..named(0, "List")
    }];
    let turn = s.turn;
    let last = true;
    s.handle(30, Event::Found { turn, targets, last });
    assert!(s.is_showing());
    let scenes = crate::scene::Scene::of(&s.view(), &s.screens, crate::words::Tongue::English);
    assert!(!scenes.is_empty(), "the keyboard is ours and nothing says so");
}

#[test]
fn a_menu_that_opens_gets_its_letters_without_asking() {
    let mut s = open(3);
    press(&mut s, 's');
    let turn = s.turn;
    s.handle(190, Event::Clicked { turn });
    assert!(s.is_idle(), "Esc and the rest go to the menu meanwhile");
    let effects = s.handle(200, Event::MenuOpened { turn });
    let opened = Scope::Opened;
    let reads = |effects: &[Effect]| {
        let mut all = effects.iter();
        all.any(|e| matches!(e, Effect::Read { scope, .. } if *scope == opened))
    };
    assert!(reads(&effects));
    // The menu takes the front: that is not a reason to give up.
    assert!(reads(&s.handle(210, Event::ScreenChanged)));
    let (turn, targets, last) = (s.turn, targets(0, 2), true);
    s.handle(230, Event::Found { turn, targets, last });
    assert!(s.is_showing());
    s.handle(240, Event::Key(Key::of(Code::Escape)));
    assert!(s.is_idle());
}

#[test]
fn a_menu_that_opens_too_late_is_left_alone() {
    let mut s = open(3);
    press(&mut s, 's');
    let turn = s.turn;
    s.handle(190, Event::Clicked { turn });
    let (what, screen) = (Activation::Grid, SCREEN);
    s.handle(195, Event::Activate { what, screen });
    assert!(s.handle(200, Event::MenuOpened { turn }).is_empty());
    s.handle(210, Event::Key(Key::of(Code::Escape)));
    assert!(s.handle(220, Event::MenuOpened { turn }).is_empty());
}

#[test]
fn a_menu_without_letters_is_not_worth_a_message() {
    for fails in [false, true] {
        let mut s = open(3);
        press(&mut s, 's');
        let turn = s.turn;
        s.handle(190, Event::Clicked { turn });
        s.handle(200, Event::MenuOpened { turn });
        let turn = s.turn;
        let effects = if fails {
            let why = Refusal::TimedOut;
            s.handle(230, Event::ReadFailed { turn, why })
        } else {
            let (targets, last) = (Vec::new(), true);
            s.handle(230, Event::Found { turn, targets, last })
        };
        assert!(s.is_idle());
        assert!(!effects.iter().any(|e| matches!(e, Effect::Tell(_))));
    }
}

#[test]
fn alt_gr_counts_as_alt() {
    let alt_gr = Modifiers {
        ctrl: true,
        alt: true,
        shift: false,
    };
    assert_eq!(Click::from_modifiers(alt_gr), Click::Double);
}

/// The outside world, tracking what the effects leave in place.
#[derive(Default)]
struct World {
    captured: bool,
    drawn: bool,
    escape: bool,
    pending: Vec<Turn>,
    /// The only reading or click whose answer may still matter.
    current: Option<Turn>,
    shown: Vec<(String, TargetId)>,
    typed: String,
}

impl World {
    fn wait_for(&mut self, turn: Turn) {
        self.pending.push(turn);
        self.current = Some(turn);
    }
}

fn event_from(kind: u8, a: u32, b: u32, s: &Session, world: &World) -> Event {
    let turn = match (a % 5, world.pending.last()) {
        (0, _) => Turn(a % 40),
        (1, _) if !world.pending.is_empty() => world.pending[b as usize % world.pending.len()],
        (_, Some(&turn)) => turn,
        _ => s.turn,
    };
    let code = [
        Code::Escape,
        Code::Enter,
        Code::Backspace,
        Code::Tab,
        Code::Space,
        Code::Up,
        Code::Down,
        Code::PageDown,
        Code::Other,
    ];
    let modifiers = Modifiers {
        shift: b & 1 == 1,
        ctrl: b & 2 == 2,
        alt: b & 4 == 4,
    };
    match kind {
        0..=2 => {
            let what = [
                LABELS,
                Activation::Labels(Scope::Everything),
                Activation::Search,
                Activation::Grid,
                Activation::Scroll,
            ];
            Event::Activate {
                what: what[a as usize % what.len()],
                screen: SCREEN,
            }
        }
        3..=8 => Event::Found {
            turn,
            targets: targets(b % 30, a % 60),
            last: !b.is_multiple_of(3),
        },
        9 => Event::ReadFailed {
            turn,
            why: Refusal::Elevated,
        },
        10 | 11 => Event::Clicked { turn },
        12 => Event::MenuOpened {
            turn: Turn(s.turn.0.wrapping_sub(b % 3)),
        },
        13 => Event::ClickRefused {
            turn,
            why: Refusal::Moved,
        },
        14 if b.is_multiple_of(2) => Event::WindowMoved,
        14 => Event::ScreenChanged,
        15 => Event::CaptureLost(Notice::KeyboardUnavailable),
        16 | 17 => Event::Tick,
        18 => Event::Stop,
        19..=21 => Event::Key(Key {
            text: b.is_multiple_of(2).then_some('b'),
            ..Key::of(code[a as usize % code.len()]).with(modifiers)
        }),
        22..=24 => {
            // Aim at a label that exists, so sequences get as far as a click.
            let wanted = world.shown.get(a as usize % world.shown.len().max(1));
            let next = wanted.and_then(|(label, _)| label.chars().nth(world.typed.chars().count()));
            Event::Key(Key::letter(next.unwrap_or('s')).with(modifiers))
        }
        _ => {
            let letters: Vec<char> = DEFAULT_ALPHABET.chars().collect();
            Event::Key(Key::letter(letters[a as usize % letters.len()]).with(modifiers))
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: crate::test_cases(), ..Default::default() })]

    /// Properties 1, 3, 4, 5, 6 and 8 over random sequences, late answers,
    /// failures and timeouts included.
    #[test]
    fn whatever_happens_the_rules_hold(
        steps in prop::collection::vec((0u8..30, any::<u32>(), any::<u32>(), 0u64..900), 1..60)
    ) {
        let mut s = session();
        let mut world = World::default();
        let mut now = 0;
        for (kind, a, b, wait) in steps {
            now += wait;
            let event = event_from(kind, a, b, &s, &world);
            let searching = matches!(s.view(), View::Search { .. });
            let selected = match s.view() {
                View::Search { entries, query } => {
                    query.matches.get(query.selected).map(|&i| entries[i].target.id)
                }
                _ => None,
            };
            let escape = matches!(event, Event::Key(Key { code: Code::Escape, .. }));
            let letter = match event {
                Event::Key(Key { code: Code::Letter(l), .. }) => Some(l),
                _ => None,
            };
            let from_key = matches!(event, Event::Key(_));
            let answers = match event {
                Event::Found { turn, .. }
                | Event::ReadFailed { turn, .. }
                | Event::Clicked { turn }
                | Event::ClickRefused { turn, .. } => Some(turn),
                _ => None,
            };
            let before = labels(&s);
            let effects = s.handle(now, event);
            if answers.is_some_and(|turn| world.current != Some(turn)) {
                prop_assert!(effects.is_empty(), "a late answer did something");
                prop_assert_eq!(&before, &labels(&s));
            }
            for effect in effects {
                match effect {
                    Effect::Capture(on) => {
                        prop_assert_ne!(world.captured, on, "capture asked twice");
                        world.captured = on;
                    }
                    Effect::Draw => {
                        prop_assert!(world.captured, "labels visible while keys leak below");
                        world.drawn = true;
                    }
                    Effect::Clear => world.drawn = false,
                    Effect::WatchEscape(on) => world.escape = on,
                    Effect::Read { turn, .. } => world.wait_for(turn),
                    Effect::Click { turn, target, .. } => {
                        world.wait_for(turn);
                        prop_assert!(from_key, "a click nobody asked for");
                        if searching {
                            prop_assert_eq!(Some(target), selected);
                        } else {
                            let label = format!("{}{}", world.typed, letter.unwrap());
                            let owner = world.shown.iter().find(|(l, _)| *l == label).map(|(_, id)| *id);
                            prop_assert_eq!(Some(target), owner, "clicked something else");
                        }
                    }
                    Effect::ClickAt { turn, .. } => world.wait_for(turn),
                    Effect::Abandon => world.current = None,
                    Effect::Scroll { .. } | Effect::Tell(_) => {}
                }
            }
            prop_assert_eq!(world.captured, s.is_showing());
            prop_assert_eq!(world.drawn, s.is_showing());
            prop_assert_eq!(world.captured, !matches!(s.view(), View::Nothing));
            prop_assert_eq!(world.escape, !s.is_idle(), "Esc would not cancel");
            if escape {
                prop_assert!(s.is_idle(), "Esc did not cancel");
            }
            world.shown = labels(&s);
            world.typed = match s.view() {
                View::Labels { typed, .. } => typed.to_owned(),
                _ => String::new(),
            };
        }
        // Left alone, it always lets go.
        if let Some(deadline) = s.deadline() {
            s.handle(deadline, Event::Tick);
            prop_assert!(s.is_idle());
        }
    }
}
