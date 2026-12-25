//! Where each label goes: touching its element, off its text, on screen, and
//! never hidden behind another label.

use std::collections::HashMap;

use crate::geometry::{Point, Rect};

/// How much of a label the others may cover, all together, in percent.
const MAX_COVER: i64 = 40;
const CELL: i32 = 64;

/// Labels already placed, or elements, indexed by coarse cells.
#[derive(Default)]
struct Index {
    cells: HashMap<(i32, i32), Vec<usize>>,
    /// Each one, and how much of it is covered.
    rects: Vec<(Rect, i64)>,
}

impl Index {
    fn cells_of(rect: &Rect) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (left, right) = (rect.left.div_euclid(CELL), (rect.right - 1).div_euclid(CELL));
        let (top, bottom) = (rect.top.div_euclid(CELL), (rect.bottom - 1).div_euclid(CELL));
        (top..=bottom).flat_map(move |y| (left..=right).map(move |x| (x, y)))
    }

    fn add(&mut self, rect: Rect) {
        for cell in Self::cells_of(&rect) {
            self.cells.entry(cell).or_default().push(self.rects.len());
        }
        self.rects.push((rect, 0));
    }

    /// Adds one, over or under the others: they are not drawn in this order.
    fn cover(&mut self, rect: Rect) {
        let below: Vec<_> = self.shared(&rect).collect();
        let mut total = 0;
        for (i, shared) in below {
            self.rects[i].1 += shared;
            total += shared;
        }
        self.add(rect);
        if let Some(added) = self.rects.last_mut() {
            added.1 = total;
        }
    }

    /// Which ones share some area with this one, and how much. A rectangle that
    /// spans several cells counts once, in the cell where the overlap starts.
    fn shared(&self, rect: &Rect) -> impl Iterator<Item = (usize, i64)> {
        let rect = *rect;
        Self::cells_of(&rect).flat_map(move |cell| {
            let here = self.cells.get(&cell).into_iter().flatten();
            here.filter_map(move |&i| {
                let shared = rect.intersect(&self.rects[i].0);
                let starts_here = (shared.left.div_euclid(CELL), shared.top.div_euclid(CELL)) == cell;
                (shared.area() > 0 && starts_here).then_some((i, shared.area()))
            })
        })
    }

    /// Total shared area, and the largest part, in percent, that this one or
    /// any of them would have covered.
    fn overlap(&self, rect: &Rect) -> (i64, i64) {
        let part = |covered: i64, of: &Rect| (covered * 100 + of.area() - 1) / of.area().max(1);
        let (total, worst) = self.shared(rect).fold((0, 0), |(total, worst), (i, shared)| {
            let (other, covered) = &self.rects[i];
            (total + shared, worst.max(part(covered + shared, other)))
        });
        (total, worst.max(part(total, rect)))
    }
}

const SPOTS: usize = 10;
/// What choosing each spot costs by itself, in parts of the label's area out
/// of 24. The two that straddle a corner could belong to either neighbour.
const EFFORT: [i64; SPOTS] = [0, 1, 3, 4, 5, 5, 6, 16, 16, 9];

/// Where a label may go, best first: beside its element, then hanging from it,
/// and over it only when nothing else is left.
fn spots(target: Rect, (width, height): (i32, i32), screen: &Rect) -> [Rect; SPOTS] {
    let middle = target.top + (target.height() - height) / 2;
    let tuck = height / 4;
    let center = target.center().x - width / 2;
    [
        (target.left - width, middle),
        (center, target.bottom - tuck),
        (target.left - tuck, target.bottom - tuck),
        (center, target.top - height + tuck),
        (target.left - tuck, target.top - height + tuck),
        (target.right, middle),
        (target.left, target.bottom - height),
        (target.right - width / 2, target.bottom - height / 2),
        (target.right - width / 2, target.top - height / 2),
        (target.left, middle),
    ]
    .map(|(x, y)| Rect::sized(x, y, width, height).moved_inside(screen))
}

/// The icon in the middle of a small button: what tells it from the next one.
/// Wider elements have text, and nobody says where it starts.
fn icon_of(target: Rect, label_height: i32) -> Option<Rect> {
    let side = target.width().min(target.height()).min(label_height * 4 / 5);
    let center = target.center();
    (target.width() <= label_height * 5 / 2)
        .then(|| Rect::sized(center.x - side / 2, center.y - side / 2, side, side))
}

/// Splits items into groups, largest first: the ones of the same size that
/// share a row or a column with another of the group. A list or a grid whose
/// labels jump from side to side is hard to scan, so each group decides together.
fn groups_of(items: &[(Rect, (i32, i32))]) -> Vec<Vec<usize>> {
    fn root(parents: &mut [usize], mut i: usize) -> usize {
        while parents[i] != i {
            parents[i] = parents[parents[i]];
            i = parents[i];
        }
        i
    }
    let mut parents: Vec<usize> = (0..items.len()).collect();
    let mut seen = HashMap::new();
    for (i, (rect, _)) in items.iter().enumerate() {
        for line in [(true, rect.left, rect.height()), (false, rect.top, rect.height())] {
            let other = *seen.entry(line).or_insert(i);
            let (a, b) = (root(&mut parents, i), root(&mut parents, other));
            parents[a.max(b)] = a.min(b);
        }
    }
    let mut groups = vec![Vec::new(); items.len()];
    for i in 0..items.len() {
        groups[root(&mut parents, i)].push(i);
    }
    groups.retain(|group| !group.is_empty());
    groups.sort_by_key(|group| std::cmp::Reverse(group.len()));
    groups
}

/// Places labels one batch at a time; what is placed does not move.
#[derive(Default)]
pub struct Layout {
    labels: Index,
    elements: Index,
    icons: Index,
    /// Screens without a gap left for a label of that size. Looking again for
    /// each of the next ones would hold back the keyboard.
    full: Vec<(Rect, (i32, i32))>,
    /// Spots looked at so far in search of a gap.
    looks: usize,
}

impl Layout {
    /// `items` are the elements and the size of the label each one gets.
    /// `screens` are the monitors, never empty.
    pub fn place(&mut self, items: &[(Rect, (i32, i32))], screens: &[Rect]) -> Vec<Rect> {
        for &(rect, (_, height)) in items {
            // Tall elements are background: covering a bit of them is free.
            if rect.height() <= height * 4 {
                self.elements.add(rect);
                if let Some(icon) = icon_of(rect, height) {
                    self.icons.add(icon);
                }
            }
        }
        let mut places = vec![None; items.len()];
        for group in groups_of(items) {
            let spot = self.shared_spot(&group, items, screens);
            for i in group {
                let (rect, size) = items[i];
                places[i] = Some(self.place_one(rect, size, screens, spot));
            }
        }
        places.into_iter().flatten().collect()
    }

    /// The side that suits a whole group best.
    fn shared_spot(&self, group: &[usize], items: &[(Rect, (i32, i32))], screens: &[Rect]) -> Option<usize> {
        if group.len() < 2 {
            return None;
        }
        (0..SPOTS).min_by_key(|&order| {
            let mut placed = Index::default();
            let mut total = 0;
            for &i in group {
                let (rect, size) = items[i];
                let spot = spots(rect, size, &screen_of(rect.center(), screens))[order];
                let area = i64::from(size.0) * i64::from(size.1);
                // One that cannot go there breaks the group: count it dearly.
                total +=
                    self.cost(rect, spot, order, area).unwrap_or(area * 12) + placed.overlap(&spot).0 * 12;
                placed.add(spot);
            }
            total
        })
    }

    /// Whether a label there would look like the one of another element: it
    /// holds its centre or half of it.
    fn misleads(&self, target: &Rect, spot: &Rect) -> bool {
        self.elements.shared(spot).any(|(i, shared)| {
            let other = self.elements.rects[i].0;
            (other.contains(spot.center()) || shared * 2 >= spot.area()) && !other.encloses(target)
        })
    }

    /// Lower is better; `None` when it would hide another label.
    fn cost(&self, target: Rect, spot: Rect, order: usize, label_area: i64) -> Option<i64> {
        let (over_labels, worst) = self.labels.overlap(&spot);
        if worst > MAX_COVER {
            return None;
        }
        let (mut over_elements, _) = self.elements.overlap(&spot);
        // A tall button has room around its icon. Better there than on the
        // button next to it, where nobody could tell whose label it is.
        // A short one is a line of text: covering that hides what it says.
        let own = target.intersect(&spot).area();
        if target.height() * 2 >= spot.height() * 3 {
            over_elements -= own * 3 / 4;
        } else {
            over_elements += own * 6;
        }
        if self.misleads(&target, &spot) {
            over_elements += label_area;
        }
        let (over_icons, _) = self.icons.overlap(&spot);
        Some(over_labels * 12 + over_icons * 8 + over_elements + label_area * EFFORT[order] / 24)
    }

    fn place_one(&mut self, target: Rect, size: (i32, i32), screens: &[Rect], shared: Option<usize>) -> Rect {
        let screen = screen_of(target.center(), screens);
        let label_area = i64::from(size.0) * i64::from(size.1);
        let spots = spots(target, size, &screen);
        let costs = spots.iter().enumerate().filter_map(|(order, &spot)| {
            let cost = self.cost(target, spot, order, label_area)?;
            // Leaving the group has to be worth it.
            let alone = shared.is_some_and(|shared| shared != order);
            Some((cost + if alone { label_area * 3 / 2 } else { 0 }, spot))
        });
        let place = costs
            .min_by_key(|&(cost, _)| cost)
            .map(|(_, spot)| spot)
            .unwrap_or_else(|| self.nearest_gap(target.center(), size.0, size.1, &screen));
        self.labels.cover(place);
        place
    }

    /// Rings around the element until a spot leaves every label readable.
    fn nearest_gap(&mut self, center: Point, width: i32, height: i32, screen: &Rect) -> Rect {
        let (step_x, step_y) = (width * 2 / 3, height * 2 / 3);
        let rings = (screen.width() / step_x.max(1)).max(screen.height() / step_y.max(1)) + 1;
        let mut least = (
            i64::MAX,
            Rect::sized(center.x, center.y, width, height).moved_inside(screen),
        );
        let full = self
            .full
            .iter()
            .any(|&(s, (w, h))| s == *screen && w <= width && h <= height);
        // One step outside still gives a spot against the edge; two, the same.
        let near = Rect::new(
            screen.left - step_x,
            screen.top - step_y,
            screen.right + step_x,
            screen.bottom + step_y,
        );
        for ring in 1..=rings {
            if ring > 1 && full {
                return least.1;
            }
            for row in -ring..=ring {
                let stride = if row.abs() == ring { 1 } else { 2 * ring };
                for column in (-ring..=ring).step_by(stride as usize) {
                    let (x, y) = (center.x + column * step_x, center.y + row * step_y);
                    if !near.contains(Point { x, y }) {
                        continue;
                    }
                    let spot = Rect::sized(x, y, width, height).moved_inside(screen);
                    self.looks += 1;
                    let (_, worst) = self.labels.overlap(&spot);
                    if worst <= MAX_COVER {
                        return spot;
                    }
                    if worst < least.0 {
                        least = (worst, spot);
                    }
                }
            }
        }
        self.full.push((*screen, (width, height)));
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
}
