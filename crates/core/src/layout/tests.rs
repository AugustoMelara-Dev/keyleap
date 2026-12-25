use super::*;
use proptest::prelude::*;

const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);
const SIZE: (i32, i32) = (28, 20);

fn place(targets: &[Rect]) -> Vec<Rect> {
    let items: Vec<_> = targets.iter().map(|&t| (t, SIZE)).collect();
    Layout::default().place(&items, &[SCREEN])
}

/// A sheet full of cells at the largest label size. Placing runs on the
/// thread that hears Esc, so what counts is the work, not the clock.
#[test]
fn a_full_sheet_with_huge_labels_is_not_searched_over_and_over() {
    let cells = (0..1350).map(|i| Rect::sized(i % 30 * 64, i / 30 * 20, 64, 20));
    let items: Vec<_> = cells.map(|cell| (cell, (56, 40))).collect();
    let mut layout = Layout::default();
    let places = layout.place(&items, &[SCREEN]);
    assert_eq!(places.len(), items.len());
    assert!(layout.looks <= 600_000, "{} spots looked at", layout.looks);
}

/// Every cell of a full screen, with letters almost as big as them.
#[test]
fn no_label_disappears_when_there_is_no_room_for_all() {
    let cells = (0..984).map(|i| Rect::sized(i % 24 * 80, i / 24 * 26, 80, 26));
    let items: Vec<_> = cells.map(|cell| (cell, (52, 40))).collect();
    let places = Layout::default().place(&items, &[SCREEN]);
    for (i, place) in places.iter().enumerate() {
        assert!(SCREEN.encloses(place));
        let covered: i64 = places
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != i)
            .map(|(_, other)| place.intersect(other).area())
            .sum();
        assert!(covered < place.area(), "the label of {i} cannot be seen");
    }
}

#[test]
fn a_lone_link_keeps_its_text_visible() {
    let link = Rect::sized(200, 200, 120, 18);
    let label = place(&[link])[0];
    assert_eq!(label.intersect(&link).area(), 0);
    assert!((1..=4).contains(&(link.left - label.right)), "{label:?}");
}

#[test]
fn an_element_against_the_edge_keeps_its_label_on_screen() {
    let label = place(&[Rect::sized(0, 0, 16, 16)])[0];
    assert!(SCREEN.encloses(&label));
}

#[test]
fn toolbar_icons_do_not_cover_each_other() {
    let icons: Vec<Rect> = (0..12).map(|i| Rect::sized(300 + i * 34, 60, 32, 32)).collect();
    let labels = place(&icons);
    for (i, a) in labels.iter().enumerate() {
        for b in &labels[i + 1..] {
            assert_eq!(a.intersect(b).area(), 0, "{a:?} {b:?}");
        }
    }
}

#[test]
fn a_label_in_a_packed_toolbar_stays_on_its_own_button() {
    let mut targets: Vec<Rect> = (0..8).map(|i| Rect::sized(110 + i * 48, 90, 47, 46)).collect();
    targets.push(Rect::sized(110, 136, 380, 26));
    targets.push(Rect::sized(110, 64, 380, 26));
    let labels = place(&targets);
    for (label, button) in labels.iter().zip(&targets).take(8) {
        assert!(
            label.intersect(button).area() * 2 > label.area(),
            "{label:?} {button:?}"
        );
    }
}

#[test]
fn a_list_beside_icons_keeps_its_labels_in_one_column() {
    let mut targets: Vec<Rect> = (0..5).map(|i| Rect::sized(12, 40 + i * 44, 38, 38)).collect();
    targets.extend((0..18).map(|i| Rect::sized(62, 70 + i * 22, 290, 22)));
    let labels = place(&targets);
    let column: Vec<i32> = labels[5..].iter().map(|l| l.left).collect();
    assert!(column.iter().all(|&left| left == column[0]), "{column:?}");
}

#[test]
fn a_grid_of_equal_buttons_puts_every_label_on_the_same_side() {
    // The gap is narrower than a label, and the first column has more room.
    let buttons: Vec<Rect> = (0..60)
        .map(|i| Rect::sized(31 + i % 6 * 150, 105 + i / 6 * 44, 130, 32))
        .collect();
    let labels = place(&buttons);
    let side = |i: usize| (labels[i].left - buttons[i].left, labels[i].top - buttons[i].top);
    assert!((0..60).all(|i| side(i) == side(0)));
}

#[test]
fn the_buttons_of_a_window_keep_their_icons_in_sight() {
    // Against the top of the screen, with a toolbar just below.
    let mut buttons: Vec<Rect> = (0..3).map(|i| Rect::sized(1295 + i * 45, 1, 45, 33)).collect();
    buttons.extend([1300, 1319, 1340, 1375, 1397].map(|x| Rect::sized(x, 41, 22, 22)));
    for (button, label) in buttons.iter().zip(place(&buttons)) {
        let icon = Rect::sized(button.center().x - 5, button.center().y - 5, 10, 10);
        assert_eq!(label.intersect(&icon).area(), 0, "{button:?} {label:?}");
    }
}

#[test]
fn a_link_against_the_edge_can_still_be_read() {
    let links: Vec<Rect> = (0..40)
        .map(|i| Rect::sized(16 + i % 4 * 116, 96 + i / 4 * 20, 40, 17))
        .collect();
    for (link, label) in links.iter().zip(place(&links)) {
        assert_eq!(label.intersect(link).area(), 0, "{link:?} {label:?}");
    }
}

#[test]
fn labels_stay_off_the_words_of_their_element_and_of_the_next_one() {
    // Buttons, tabs over a path, and the headers of a list.
    let mut all: Vec<Rect> = (0..30)
        .map(|i| Rect::sized(40 + i % 6 * 110, 40 + i / 6 * 36, 100, 26))
        .collect();
    all.extend((0..3).map(|i| Rect::sized(760 + i * 110, 60, 100, 34)));
    all.extend((0..5).map(|i| Rect::sized(760 + i * 72, 110, 70, 24)));
    all.extend((0..4).map(|i| Rect::sized(760 + i * 120, 210, 120, 24)));
    let labels = place(&all);
    for (label, own) in labels.iter().zip(&all) {
        for one in &all {
            let words = Rect::sized(one.left, one.center().y - 5, one.width(), 10);
            assert_eq!(label.intersect(&words).area(), 0, "{label:?} on {one:?}");
            let touched = |r: &Rect| label.intersect(r).area();
            assert!(one == own || touched(one) == 0 || touched(own) > touched(one));
        }
    }
}

#[test]
fn the_column_against_the_edge_has_its_labels_on_one_side() {
    // Wide enough for the others to have theirs on the left.
    let links: Vec<Rect> = (0..120)
        .map(|i| Rect::sized(8 + i % 4 * 80, 10 + i / 4 * 20, 38 + i / 40 * 7, 16))
        .collect();
    let labels = place(&links);
    let sides: Vec<bool> = (0..120)
        .step_by(4)
        .map(|i| labels[i].left > links[i].left)
        .collect();
    assert!(sides.iter().all(|&side| side == sides[0]), "{sides:?}");
    for (label, link) in labels.iter().zip(&links) {
        let first = Rect::sized(link.left, link.top + 4, 8, 8);
        assert_eq!(label.intersect(&first).area(), 0, "{label:?} on {link:?}");
    }
}

#[test]
fn a_dense_screen_gets_the_same_layout() {
    // A sidebar, wide rows next to it and a toolbar.
    let mut items: Vec<Rect> = (0..20).map(|i| Rect::sized(0, 100 + i * 28, 200, 28)).collect();
    items.extend((0..20).map(|i| Rect::sized(204, 100 + i * 28, 560, 28)));
    items.extend((0..12).map(|i| Rect::sized(204 + i * 44, 40, 40, 48)));
    let place = |by: i32| {
        let big = |r: &Rect| Rect::new(r.left * by, r.top * by, r.right * by, r.bottom * by);
        let sized: Vec<_> = items.iter().map(|r| (big(r), (28 * by, 20 * by))).collect();
        Layout::default().place(&sized, &[big(&SCREEN)])
    };
    let normal = place(1);
    for (small, large) in normal.iter().zip(place(2)) {
        assert_eq!((small.left * 2, small.top * 2), (large.left, large.top));
    }
}

/// Pixels of a label that no later one covers, in percent.
fn visible(labels: &[Rect], i: usize) -> i64 {
    let a = labels[i];
    let later: Vec<Rect> = labels[i + 1..]
        .iter()
        .map(|b| a.intersect(b))
        .filter(|b| !b.is_empty())
        .collect();
    let points = (a.top..a.bottom).flat_map(|y| (a.left..a.right).map(move |x| Point { x, y }));
    let free = points.filter(|&p| !later.iter().any(|b| b.contains(p))).count();
    free as i64 * 100 / a.area()
}

#[test]
fn long_labels_that_arrive_later_leave_the_short_ones_readable() {
    let icons: Vec<Rect> = (0..500)
        .map(|i| Rect::sized(200 + i % 25 * 22, 100 + i / 25 * 18, 22, 18))
        .collect();
    let sized = |icons: &[Rect], size| icons.iter().map(|&r| (r, size)).collect::<Vec<_>>();
    let mut layout = Layout::default();
    let mut labels = layout.place(&sized(&icons[..60], (17, 20)), &[SCREEN]);
    labels.extend(layout.place(&sized(&icons[60..], (44, 20)), &[SCREEN]));
    for i in 0..labels.len() {
        assert!(visible(&labels, i) >= 60, "label {i}: {} %", visible(&labels, i));
    }
}

/// The address bar of a file manager: buttons of three heights, some inside
/// others, and narrower than a label.
#[test]
fn the_labels_of_a_crowded_bar_share_one_line() {
    let bar = [
        (209, 48, 1063, 80),
        (222, 56, 238, 72),
        (247, 52, 273, 76),
        (273, 52, 335, 76),
        (335, 52, 359, 76),
        (359, 52, 457, 76),
        (457, 52, 481, 76),
        (481, 52, 555, 76),
    ]
    .map(|(left, top, right, bottom)| Rect::new(left, top, right, bottom));
    let labels = place(&bar);
    // The first is the field that holds the others: it is behind them.
    assert!(labels[1..].iter().all(|l| l.top == labels[1].top), "{labels:?}");
    for (i, a) in labels.iter().enumerate().skip(1) {
        let x = a.center().x;
        assert!(
            (bar[i].left - 7..bar[i].right + 7).contains(&x),
            "{a:?} for {:?}",
            bar[i]
        );
        assert!(
            labels[i + 1..].iter().all(|b| a.intersect(b).is_empty()),
            "{labels:?}"
        );
    }
}

proptest! {
    /// Property 9: on screen, and no label hidden by another.
    #[test]
    fn labels_stay_on_screen_and_readable(
        targets in prop::collection::vec((-1920i32..1900, 0i32..1070, 3i32..300, 3i32..60), 1..400),
        stacked in 0usize..60,
        batches in 1usize..4,
    ) {
        let screens = [SCREEN, Rect::new(-1920, 0, 0, 1080)];
        let mut items: Vec<(Rect, (i32, i32))> =
            targets.iter().map(|&(x, y, w, h)| (Rect::sized(x, y, w, h), SIZE)).collect();
        items.extend(std::iter::repeat_n(items[0], stacked));
        let mut layout = Layout::default();
        let mut labels = Vec::new();
        for (i, batch) in items.chunks_mut(targets.len().div_ceil(batches)).enumerate() {
            // Each batch gets longer labels than the one before.
            batch.iter_mut().for_each(|(_, size)| size.0 = 17 + i.min(3) as i32 * 9);
            labels.extend(layout.place(batch, &screens));
        }
        prop_assert_eq!(labels.len(), items.len());
        for (i, a) in labels.iter().enumerate() {
            prop_assert!(screens.iter().any(|s| s.encloses(a)), "off screen: {:?}", a);
            prop_assert!(visible(&labels, i) >= 100 - MAX_COVER, "{:?} is hidden", a);
        }
    }
}

/// The end of the taskbar: icons, the clock, the bell and a thin strip that
/// shows the desktop. Half a letter of one under the other is a code to guess.
#[test]
fn no_label_hides_a_letter_of_the_next_one() {
    let icons = [1686, 1718, 1750, 1778, 1806, 1880, 1908, 1920];
    let icons = icons.windows(2).map(|x| Rect::new(x[0], 1032, x[1], 1080));
    let items: Vec<_> = icons.map(|icon| (icon, (26, 20))).collect();
    let places = Layout::default().place(&items, &[SCREEN]);
    for (i, a) in places.iter().enumerate() {
        for b in &places[i + 1..] {
            assert!(a.intersect(b).area() * 5 <= a.area(), "{a:?} {b:?}");
        }
    }
}

/// Cut, copy, rename and delete at the end of a menu: a picture and its name
/// under it.
#[test]
fn a_name_under_its_picture_can_be_read() {
    for size in [(17, 20), (28, 20)] {
        let buttons = (0..4).map(|i| Rect::sized(726 + i * 65, 723, 56, 48));
        let items: Vec<_> = buttons.map(|button| (button, size)).collect();
        for ((button, _), label) in items.iter().zip(Layout::default().place(&items, &[SCREEN])) {
            let name = Rect::new(button.left, button.top + 30, button.right, button.bottom - 4);
            assert_eq!(name.intersect(&label).area(), 0, "{label:?} on {button:?}");
        }
    }
}
