use super::*;
use crate::geometry::{Rect, Screen};
use crate::keys::{Code, Key, Modifiers};
use crate::labels::DEFAULT_ALPHABET;
use crate::target::ForeignText;

mod again;
mod search;
mod world;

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

fn named(id: u32, name: &str) -> Target {
    Target {
        name: ForeignText::new(name),
        ..targets(id, 1).remove(0)
    }
}

fn clicked(effects: &[Effect]) -> Option<TargetId> {
    effects.iter().find_map(|effect| match effect {
        Effect::Click { target, .. } => Some(*target),
        _ => None,
    })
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
fn labels_grow_with_the_scale_of_their_screen() {
    let settings = session().settings;
    assert_eq!(settings.label_size(2, 100), (28, 20));
    assert_eq!(settings.label_size(2, 200), (56, 40));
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

/// Notepad answers with two windows, and only one of them scrolls.
#[test]
fn a_single_panel_that_comes_in_the_first_of_two_parts_scrolls_too() {
    let mut s = session();
    let what = Activation::Scroll;
    s.handle(0, Event::Activate { what, screen: SCREEN });
    let turn = s.turn;
    for (targets, last) in [(targets(7, 1), false), (Vec::new(), true)] {
        s.handle(20, Event::Found { turn, targets, last });
    }
    let effects = press(&mut s, 'j');
    assert!(
        matches!(
            effects[..],
            [Effect::Scroll {
                target: TargetId(7),
                ..
            }]
        ),
        "{effects:?}"
    );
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
fn alt_gr_counts_as_alt() {
    let alt_gr = Modifiers {
        ctrl: true,
        alt: true,
        shift: false,
    };
    assert_eq!(Click::from_modifiers(alt_gr), Click::Double);
}

#[test]
fn space_in_the_grid_clicks_inside_what_is_shown() {
    for code in [Code::Space, Code::Enter] {
        let mut s = session();
        let what = Activation::Grid;
        s.handle(0, Event::Activate { what, screen: SCREEN });
        press(&mut s, 'a');
        let View::Grid(view) = s.view() else {
            panic!("no grid")
        };
        let shown = view.cells.iter().filter(|cell| cell.label.starts_with('a'));
        let shown: Vec<Rect> = shown.map(|cell| cell.rect).collect();
        let effects = s.handle(100, Event::Key(Key::of(code)));
        let Some(Effect::ClickAt { point, .. }) = effects.last() else {
            panic!("no click")
        };
        assert!(shown.iter().any(|rect| rect.contains(*point)), "{point:?}");
    }
}

/// At work people have an account and someone else has the one that installs.
#[test]
fn a_program_that_hides_its_rights_is_taken_for_one_with_more_than_ours() {
    use Rights::*;
    assert!(Administrator.are_above(Usual));
    assert!(Secret.are_above(Usual));
    for theirs in [Usual, Nobody] {
        assert!(!theirs.are_above(Usual));
    }
    for theirs in [Administrator, Usual, Secret, Nobody] {
        assert!(!theirs.are_above(Administrator));
    }
}

#[test]
fn the_letter_that_chooses_a_panel_does_not_scroll_it_while_it_is_held() {
    let mut s = session();
    let what = Activation::Scroll;
    s.handle(0, Event::Activate { what, screen: SCREEN });
    let (turn, targets, last) = (s.turn, targets(0, 3), true);
    s.handle(20, Event::Found { turn, targets, last });
    press(&mut s, 'd');
    let mut held = Key::letter('d');
    held.repeat = true;
    assert!(s.handle(500, Event::Key(held)).is_empty());
    assert!(!press(&mut s, 'd').is_empty());
    assert!(!s.handle(600, Event::Key(held)).is_empty());
}
