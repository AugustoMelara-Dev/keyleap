//! Searching by name.

use super::*;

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
