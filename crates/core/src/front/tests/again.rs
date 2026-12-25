//! Several clicks with one shortcut.

use super::*;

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
