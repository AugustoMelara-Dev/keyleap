//! Anything may happen in any order, and the rules hold.

use super::*;
use proptest::prelude::*;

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
