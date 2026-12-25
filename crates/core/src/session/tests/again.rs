//! One click after another, and the menus that a click opens.

use super::*;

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

/// Sends the answer to the reading in progress.
fn answer(s: &mut Session, count: u32, first: u32) {
    let (turn, targets, last) = (s.turn, targets(first, count), true);
    s.handle(150, Event::Found { turn, targets, last });
}

#[test]
fn half_a_label_is_never_finished_on_another_window() {
    for event in [Event::ScreenChanged, Event::WindowMoved] {
        let mut s = open(40);
        s.handle(90, Event::Key(Key::of(Code::Tab)));
        let two = labels(&s)
            .into_iter()
            .find(|(label, _)| label.len() == 2 && label.ends_with('s'))
            .unwrap()
            .0;
        press(&mut s, two.chars().next().unwrap());
        let effects = s.handle(110, event);
        assert_eq!(
            effects.last(),
            Some(&Effect::Tell(Notice::Refused(Refusal::Moved)))
        );
        answer(&mut s, 5, 1000);
        assert_eq!(clicked(&press(&mut s, 's')), None);
    }
}

#[test]
fn a_name_half_written_never_turns_into_labels() {
    for event in [Event::ScreenChanged, Event::WindowMoved] {
        let mut s = open(40);
        for code in [Code::Tab, Code::Space, Code::Letter('s')] {
            s.handle(90, Event::Key(Key::of(code)));
        }
        s.handle(110, event);
        answer(&mut s, 12, 1000);
        for letter in "ave".chars() {
            assert_eq!(clicked(&press(&mut s, letter)), None);
        }
    }
}

/// Clicks the first of three labels and opens a menu with that.
fn menu_after_a_click(keep_going: bool) -> (Session, Vec<Effect>) {
    let mut s = open(3);
    if keep_going {
        s.handle(90, Event::Key(Key::of(Code::Tab)));
    }
    press(&mut s, 's');
    let turn = s.turn;
    s.handle(110, Event::Clicked { turn });
    if keep_going {
        answer(&mut s, 3, 0);
    }
    let effects = s.handle(400, Event::MenuOpened { turn });
    (s, effects)
}

#[test]
fn several_clicks_in_a_row_go_on_after_a_menu() {
    let (mut s, _) = menu_after_a_click(false);
    answer(&mut s, 3, 0);
    s.handle(160, Event::Key(Key::of(Code::Tab)));
    press(&mut s, 's');
    let turn = s.turn;
    let effects = s.handle(170, Event::Clicked { turn });
    let scope = Scope::ActiveWindow;
    assert!(matches!(effects[..], [Effect::Read { scope: read, .. }] if read == scope));
}

#[test]
fn a_menu_that_opens_late_gets_its_letters_between_clicks_too() {
    let (mut s, effects) = menu_after_a_click(true);
    let scope = Scope::Opened;
    assert!(matches!(effects.last(), Some(Effect::Read { scope: read, .. }) if *read == scope));
    answer(&mut s, 2, 500);
    assert!(matches!(s.view(), View::Labels { keep_going: true, .. }));
}

#[test]
fn a_late_menu_does_not_take_the_letters_from_who_is_typing() {
    let mut s = open(40);
    s.handle(90, Event::Key(Key::of(Code::Tab)));
    let label = labels(&s)[0].0.clone();
    label.chars().for_each(|letter| drop(press(&mut s, letter)));
    let turn = s.turn;
    s.handle(110, Event::Clicked { turn });
    answer(&mut s, 40, 0);
    let two = labels(&s)
        .into_iter()
        .find(|(label, _)| label.len() == 2)
        .unwrap()
        .0;
    press(&mut s, two.chars().next().unwrap());
    assert!(s.handle(400, Event::MenuOpened { turn }).is_empty());
}
