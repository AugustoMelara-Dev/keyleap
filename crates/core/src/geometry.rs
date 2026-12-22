//! Physical pixels in virtual-screen coordinates. Negative values are normal:
//! a monitor to the left of the main one starts below zero.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// A monitor and its scale, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub area: Rect,
    pub scale: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn sized(left: i32, top: i32, width: i32, height: i32) -> Self {
        Rect::new(left, top, left + width, top + height)
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub const fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub const fn area(&self) -> i64 {
        if self.is_empty() {
            0
        } else {
            self.width() as i64 * self.height() as i64
        }
    }

    pub const fn center(&self) -> Point {
        Point {
            x: self.left + self.width() / 2,
            y: self.top + self.height() / 2,
        }
    }

    pub const fn contains(&self, p: Point) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    pub const fn encloses(&self, other: &Rect) -> bool {
        other.left >= self.left
            && other.top >= self.top
            && other.right <= self.right
            && other.bottom <= self.bottom
    }

    /// The shared part. Empty when they do not touch.
    pub fn intersect(&self, other: &Rect) -> Rect {
        Rect::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }

    /// The nearest position inside `area`. If it does not fit, it keeps its
    /// size and aligns to the top left.
    pub fn moved_inside(&self, area: &Rect) -> Rect {
        let left = self.left.min(area.right - self.width()).max(area.left);
        let top = self.top.min(area.bottom - self.height()).max(area.top);
        Rect::sized(left, top, self.width(), self.height())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_of_a_rect_with_negative_origin() {
        assert_eq!(Rect::new(-100, -50, -80, -30).center(), Point { x: -90, y: -40 });
    }

    #[test]
    fn moving_inside_keeps_the_size() {
        let area = Rect::new(-1920, 0, 0, 1080);
        let moved = Rect::sized(-10, 1070, 28, 20).moved_inside(&area);
        assert_eq!(moved, Rect::sized(-28, 1060, 28, 20));
    }

    #[test]
    fn apart_rects_share_nothing() {
        assert_eq!(
            Rect::sized(0, 0, 5, 5).intersect(&Rect::sized(9, 9, 5, 5)).area(),
            0
        );
    }
}
