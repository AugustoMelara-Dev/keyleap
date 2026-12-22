//! What the reader finds on screen.

use std::fmt;

use crate::geometry::{Point, Rect};

/// Identifies an element within one reading. Meaningless in the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TargetId(pub u32);

/// Text that belongs to another app. It can be compared and searched, but
/// printing it shows nothing, so it cannot end up in a log by accident.
#[derive(Clone, PartialEq, Eq, Default)]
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

/// Where to click an element, best first: its centre, then the middle of each
/// quarter, because something may cover just a part of it.
pub fn click_points(rect: &Rect) -> [Point; 5] {
    let (w, h) = (rect.width() / 4, rect.height() / 4);
    let c = rect.center();
    let at = |x, y| Point { x, y };
    [
        c,
        at(rect.left + w, c.y),
        at(rect.right - 1 - w, c.y),
        at(c.x, rect.top + h),
        at(c.x, rect.bottom - 1 - h),
    ]
}

/// Removes what nobody would want a second label for, and sorts by reading
/// order. A row and the only link inside it take the same click: the smaller
/// one stays, because its rectangle is where people look.
pub fn tidy(mut targets: Vec<Target>) -> Vec<Target> {
    targets.retain(|t| t.rect.width() >= 3 && t.rect.height() >= 3);
    targets.sort_by_key(|t| (t.rect.area(), t.id));
    let mut kept: Vec<Target> = Vec::with_capacity(targets.len());
    for target in targets {
        let twin = kept.iter().any(|k| {
            let shared = k.rect.intersect(&target.rect).area();
            shared * 10 >= target.rect.area() * 8
        });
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
}
