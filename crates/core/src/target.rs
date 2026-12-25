//! What the reader finds on screen.

use std::cmp::Reverse;
use std::fmt;

use crate::geometry::{Point, Rect};

/// Identifies an element within one reading. Meaningless in the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TargetId(pub u32);

/// Text that belongs to another app. It can be compared and searched, but
/// printing it shows nothing, so it cannot end up in a log by accident.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct ForeignText(String);

impl ForeignText {
    pub fn new(text: impl Into<String>) -> Self {
        ForeignText(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ForeignText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(text of another app)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub id: TargetId,
    /// The visible part, in screen pixels.
    pub rect: Rect,
    pub name: ForeignText,
}

/// Whether any part of an element where a click would land is still visible
/// under the windows in front of it.
pub fn is_reachable(rect: &Rect, in_front: &[Rect]) -> bool {
    click_points(rect)
        .iter()
        .any(|&point| !in_front.iter().any(|window| window.contains(point)))
}

/// Where to click an element, best first: its centre, the middle of each
/// quarter, because something may cover just a part of it, and its corners,
/// where the text of a link on two lines is.
pub fn click_points(rect: &Rect) -> [Point; 9] {
    let (w, h) = (rect.width() / 4, rect.height() / 4);
    // Half a line of text in a link of two.
    let near = w.min(h).min(10);
    let (left, right) = (rect.left + near, rect.right - 1 - near);
    let (top, bottom) = (rect.top + near, rect.bottom - 1 - near);
    let c = rect.center();
    let at = |x, y| Point { x, y };
    [
        c,
        at(rect.left + w, c.y),
        at(rect.right - 1 - w, c.y),
        at(c.x, rect.top + h),
        at(c.x, rect.bottom - 1 - h),
        at(right, top),
        at(left, bottom),
        at(left, top),
        at(right, bottom),
    ]
}

/// The same for a link of a web page. When its text goes on in the next line,
/// its middle may be a hole that belongs to nobody, and browsers say that the
/// link is there. The start of the last line is always text.
pub fn link_points(rect: &Rect) -> [Point; 9] {
    let mut points = click_points(rect);
    if rect.height() >= 28 && rect.width() >= rect.height() * 3 {
        let near = (rect.height() / 4).min(10);
        let start = Point {
            x: rect.left + near * 3 / 4,
            y: rect.bottom - 1 - near,
        };
        points[6] = points[0];
        points[0] = start;
    }
    points
}

/// Whether `inner` takes nearly all of `outer`: a click on one is a click on
/// the other.
pub fn fills(inner: &Rect, outer: &Rect) -> bool {
    inner.intersect(outer).area() * 4 >= outer.area() * 3
}

/// Whether every place where `rect` would be clicked belongs to one of the
/// controls on it. Then a label of its own leads nowhere.
pub fn is_taken(rect: &Rect, controls: &[Rect]) -> bool {
    let on_it: Vec<&Rect> = controls.iter().filter(|c| !fills(c, rect)).collect();
    let taken = |point: &Point| on_it.iter().any(|control| control.contains(*point));
    click_points(rect).iter().all(taken)
}

/// Removes what nobody would want a second label for, and sorts by reading
/// order. A row and the only link inside it take the same click: the smaller
/// one stays, because its rectangle is where people look. Of two with the very
/// same place, the one read last: it is inside the other, or on top of it.
pub fn tidy(mut targets: Vec<Target>) -> Vec<Target> {
    targets.retain(|t| t.rect.width() >= 3 && t.rect.height() >= 3);
    targets.sort_by_key(|t| (t.rect.area(), Reverse(t.id)));
    let mut kept: Vec<Target> = Vec::with_capacity(targets.len());
    for target in targets {
        let twin = kept.iter().any(|k| fills(&k.rect, &target.rect));
        if !twin {
            kept.push(target);
        }
    }
    // Rows of about one line, then left to right.
    kept.sort_by_key(|t| (t.rect.center().y.div_euclid(16), t.rect.left, t.id));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: u32, rect: Rect) -> Target {
        Target {
            id: TargetId(id),
            rect,
            name: ForeignText::default(),
        }
    }

    fn ids(targets: &[Target]) -> Vec<u32> {
        targets.iter().map(|t| t.id.0).collect()
    }

    #[test]
    fn a_menu_over_half_a_button_leaves_the_other_half() {
        let button = Rect::sized(100, 100, 80, 20);
        assert!(is_reachable(&button, &[Rect::sized(130, 90, 200, 200)]));
        assert!(!is_reachable(&button, &[Rect::sized(90, 90, 200, 200)]));
    }

    /// A link that starts near the end of a line and goes on in the next.
    #[test]
    fn a_link_on_two_lines_has_a_point_on_its_text() {
        for start in (440..590).step_by(10) {
            let (first, second) = (Rect::new(start, 0, 600, 20), Rect::new(0, 20, start - 430, 40));
            let points = click_points(&Rect::new(0, 0, 600, 40));
            let on_text = |p: &Point| first.contains(*p) || second.contains(*p);
            assert!(points.iter().any(on_text), "starting at {start}");
        }
    }

    #[test]
    fn a_link_on_several_lines_is_clicked_on_its_text() {
        for (start, high) in (440..590).step_by(10).flat_map(|s| [(s, 20), (s, 32), (s, 60)]) {
            let (first, last) = (
                Rect::new(start, 0, 600, high),
                Rect::new(0, high, start - 430, high * 2),
            );
            let point = link_points(&Rect::new(0, 0, 600, high * 2))[0];
            assert!(
                first.contains(point) || last.contains(point),
                "starting at {start}"
            );
        }
        // A round picture and a button have nothing in their corners.
        for shape in [Rect::sized(0, 0, 48, 48), Rect::sized(0, 0, 90, 20)] {
            assert_eq!(link_points(&shape), click_points(&shape));
        }
    }

    #[test]
    fn a_card_has_points_around_the_button_in_its_middle() {
        let button = Rect::sized(20, 20, 260, 160);
        let points = click_points(&Rect::sized(0, 0, 300, 200));
        assert!(points.iter().any(|&p| !button.contains(p)));
    }

    #[test]
    fn printing_a_target_does_not_reveal_its_name() {
        let secret = Target {
            name: ForeignText::new("hunter2"),
            ..target(1, Rect::sized(0, 0, 9, 9))
        };
        assert!(!format!("{secret:?}").contains("hunter2"));
    }

    #[test]
    fn a_wrapper_around_the_same_button_gets_no_label() {
        let kept = tidy(vec![
            target(1, Rect::sized(0, 0, 100, 30)),
            target(2, Rect::sized(2, 1, 95, 28)),
        ]);
        assert_eq!(ids(&kept), [2]);
    }

    #[test]
    fn of_two_in_the_same_place_the_one_on_top_gets_the_label() {
        let place = Rect::sized(0, 0, 100, 30);
        assert_eq!(ids(&tidy(vec![target(1, place), target(2, place)])), [2]);
    }

    #[test]
    fn a_row_with_a_small_button_keeps_both() {
        let kept = tidy(vec![
            target(1, Rect::sized(0, 0, 400, 30)),
            target(2, Rect::sized(360, 2, 30, 26)),
        ]);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn order_is_top_to_bottom_then_left_to_right() {
        let kept = tidy(vec![
            target(1, Rect::sized(300, 101, 50, 20)),
            target(2, Rect::sized(10, 100, 50, 20)),
            target(3, Rect::sized(10, 10, 50, 20)),
        ]);
        assert_eq!(ids(&kept), [3, 2, 1]);
    }

    #[test]
    fn a_group_full_of_buttons_leads_nowhere() {
        let group = Rect::new(0, 0, 60, 20);
        let halves = [Rect::new(0, 0, 30, 20), Rect::new(30, 0, 60, 20)];
        assert!(is_taken(&group, &halves));
        assert!(!is_taken(&group, &halves[..1]));
        // The same place with another name is not a control on it.
        assert!(!is_taken(&group, &[group]));
    }
}
