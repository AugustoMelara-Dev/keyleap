//! Where each label goes: touching its element, off its text, on screen, and
//! never hidden behind another label.

use std::collections::HashMap;

use crate::geometry::{Point, Rect};

/// A label may cover at most this part of another one, in percent.
const MAX_COVER: i64 = 40;
const CELL: i32 = 64;

/// Labels already placed and elements, indexed by coarse cells.
#[derive(Default)]
struct Index {
    cells: HashMap<(i32, i32), Vec<Rect>>,
}

impl Index {
    fn cells_of(rect: &Rect) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (left, right) = (rect.left.div_euclid(CELL), (rect.right - 1).div_euclid(CELL));
        let (top, bottom) = (rect.top.div_euclid(CELL), (rect.bottom - 1).div_euclid(CELL));
        (top..=bottom).flat_map(move |y| (left..=right).map(move |x| (x, y)))
    }

    fn add(&mut self, rect: Rect) {
        for cell in Self::cells_of(&rect) {
            self.cells.entry(cell).or_default().push(rect);
        }
    }

    /// Total and largest shared area with what is indexed. A rectangle that
    /// spans several cells counts once, in the cell where the overlap starts.
    fn overlap(&self, rect: &Rect) -> (i64, i64) {
        let (mut total, mut largest) = (0, 0);
        for cell in Self::cells_of(rect) {
            for other in self.cells.get(&cell).into_iter().flatten() {
                let shared = rect.intersect(other);
                let starts_here = (shared.left.div_euclid(CELL), shared.top.div_euclid(CELL)) == cell;
                if shared.area() > 0 && starts_here {
                    total += shared.area();
                    largest = largest.max(shared.area());
                }
            }
        }
        (total, largest)
    }
}

/// Places labels one batch at a time; what is placed does not move.
#[derive(Default)]
pub struct Layout {
    labels: Index,
    elements: Index,
}

impl Layout {
    /// `items` are the elements and the size of the label each one gets.
    /// `screens` are the monitors, never empty.
    pub fn place(&mut self, items: &[(Rect, (i32, i32))], screens: &[Rect]) -> Vec<Rect> {
        for (rect, _) in items {
            // Page-wide elements are background: covering a bit of them is free.
            if rect.height() <= 80 && rect.width() <= 600 {
                self.elements.add(*rect);
            }
        }
        items
            .iter()
            .map(|&(rect, size)| self.place_one(rect, size, screens))
            .collect()
    }

    fn place_one(&mut self, target: Rect, (width, height): (i32, i32), screens: &[Rect]) -> Rect {
        let screen = screen_of(target.center(), screens);
        let label_area = i64::from(width) * i64::from(height);
        let middle = target.top + (target.height() - height) / 2;
        let tuck = height / 4;
        let spots = [
            (target.left - width, middle),
            (target.left - tuck, target.bottom - tuck),
            (target.left - tuck, target.top - height + tuck),
            (target.center().x - width / 2, target.bottom - tuck),
            (target.center().x - width / 2, target.top - height + tuck),
            (target.right - width / 2, target.bottom - height / 2),
            (target.right - width / 2, target.top - height / 2),
            (target.right, middle),
            (target.left, middle),
        ];
        let mut best: Option<(i64, Rect)> = None;
        for (order, (x, y)) in spots.into_iter().enumerate() {
            let spot = Rect::sized(x, y, width, height).moved_inside(&screen);
            let (over_labels, worst) = self.labels.overlap(&spot);
            if worst * 100 > label_area * MAX_COVER {
                continue;
            }
            let (over_elements, _) = self.elements.overlap(&spot);
            let cost = over_labels * 12 + over_elements + label_area * order as i64 / 24;
            if best.is_none_or(|(lowest, _)| cost < lowest) {
                best = Some((cost, spot));
            }
        }
        let place = match best {
            Some((_, spot)) => spot,
            None => self.nearest_gap(target.center(), width, height, &screen),
        };
        self.labels.add(place);
        place
    }

    /// Rings around the element until a spot leaves every label readable.
    fn nearest_gap(&self, center: Point, width: i32, height: i32, screen: &Rect) -> Rect {
        let label_area = i64::from(width) * i64::from(height);
        let (step_x, step_y) = (width * 2 / 3, height * 2 / 3);
        let rings = (screen.width() / step_x.max(1)).max(screen.height() / step_y.max(1)) + 1;
        let mut least = (
            i64::MAX,
            Rect::sized(center.x, center.y, width, height).moved_inside(screen),
        );
        for ring in 1..=rings {
            for row in -ring..=ring {
                let stride = if row.abs() == ring { 1 } else { 2 * ring };
                for column in (-ring..=ring).step_by(stride as usize) {
                    let spot =
                        Rect::sized(center.x + column * step_x, center.y + row * step_y, width, height)
                            .moved_inside(screen);
                    let (_, worst) = self.labels.overlap(&spot);
                    if worst * 100 <= label_area * MAX_COVER {
                        return spot;
                    }
                    if worst < least.0 {
                        least = (worst, spot);
                    }
                }
            }
        }
        least.1
    }
}

/// The monitor that holds the point, or the closest one.
pub fn screen_of(point: Point, screens: &[Rect]) -> Rect {
    let distance = |s: &Rect| {
        let dx = (s.left - point.x).max(point.x - (s.right - 1)).max(0) as i64;
        let dy = (s.top - point.y).max(point.y - (s.bottom - 1)).max(0) as i64;
        dx * dx + dy * dy
    };
    screens.iter().copied().min_by_key(distance).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);
    const SIZE: (i32, i32) = (28, 20);

    fn place(targets: &[Rect]) -> Vec<Rect> {
        let items: Vec<_> = targets.iter().map(|&t| (t, SIZE)).collect();
        Layout::default().place(&items, &[SCREEN])
    }

    #[test]
    fn a_lone_link_keeps_its_text_visible() {
        let link = Rect::sized(200, 200, 120, 18);
        let label = place(&[link])[0];
        assert_eq!(label.intersect(&link).area(), 0);
        assert_eq!(label.right, link.left);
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

    proptest! {
        /// Property 9: on screen, and no label hidden by another.
        #[test]
        fn labels_stay_on_screen_and_readable(
            targets in prop::collection::vec((-1920i32..1900, 0i32..1070, 3i32..300, 3i32..60), 1..400),
            stacked in 0usize..60,
        ) {
            let screens = [SCREEN, Rect::new(-1920, 0, 0, 1080)];
            let mut items: Vec<(Rect, (i32, i32))> =
                targets.iter().map(|&(x, y, w, h)| (Rect::sized(x, y, w, h), SIZE)).collect();
            items.extend(std::iter::repeat_n(items[0], stacked));
            let labels = Layout::default().place(&items, &screens);
            prop_assert_eq!(labels.len(), items.len());
            for (i, a) in labels.iter().enumerate() {
                prop_assert!(screens.iter().any(|s| s.encloses(a)), "off screen: {:?}", a);
                for b in &labels[i + 1..] {
                    prop_assert!(a.intersect(b).area() * 100 <= a.area() * MAX_COVER, "{:?} {:?}", a, b);
                }
            }
        }
    }
}
