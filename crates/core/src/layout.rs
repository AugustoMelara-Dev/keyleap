//! Where each label goes: touching its element, off its text, on screen, and
//! never hidden behind another label.

use std::collections::HashMap;

use crate::geometry::{Point, Rect};

mod bars;

/// How much of a label the others may cover, all together, in percent.
const MAX_COVER: i64 = 20;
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

    /// How much is covered of the one that is covered the most, in percent.
    fn worst(&self) -> i64 {
        let parts = self.rects.iter().map(|(rect, by)| by * 100 / rect.area().max(1));
        parts.max().unwrap_or(0)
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

const SPOTS: usize = 11;
/// What choosing each spot costs by itself, in parts of the label's area out
/// of 24. The two that straddle a corner could belong to either neighbour.
const EFFORT: [i64; SPOTS] = [0, 1, 3, 4, 5, 5, 6, 7, 16, 16, 9];

/// Where a label may go, best first: beside its element, then hanging from it,
/// and over it only when nothing else is left.
fn spots(target: Rect, (width, height): (i32, i32), screen: &Rect) -> [Rect; SPOTS] {
    let middle = target.top + (target.height() - height) / 2;
    let gap = (height * 3 / 20).max(1);
    let side = height / 4;
    // As far into the element as it goes without reaching its words.
    let tuck = text_of(target, height).top - target.top;
    let tuck = tuck.clamp(height / 10, height * 2 / 5);
    // A wide one starts with its words, and its middle is far from them.
    let center = if target.width() * 2 > width * 9 {
        target.left + side
    } else {
        target.center().x - width / 2
    };
    let (over, under) = (target.top - height + tuck, target.bottom - tuck);
    [
        (target.left - width - gap, middle),
        (center, under),
        (target.left - side, under),
        (center, over),
        (target.left - side, over),
        (target.right + gap, middle),
        (target.left - side, target.bottom - height + side),
        (target.left, target.bottom - height),
        (target.right - width / 2, target.bottom - height / 2),
        (target.right - width / 2, target.top - height / 2),
        (target.left, middle),
    ]
    .map(|(x, y)| Rect::sized(x, y, width, height).moved_inside(screen))
}

/// Narrow ones have an icon in the middle; wider ones have words.
fn is_icon(target: Rect, label_height: i32) -> bool {
    target.width() <= label_height * 5 / 2 && target.width() <= target.height() * 2
}

/// What tells an element from the next one: its icon, or the line where its
/// words are. Nobody says where they start or end.
fn text_of(target: Rect, label_height: i32) -> Rect {
    let center = target.center();
    if is_icon(target, label_height) {
        let side = target.width().min(target.height()).min(label_height * 4 / 5);
        return Rect::sized(center.x - side / 2, center.y - side / 2, side, side);
    }
    if target.height() > label_height * 2 && target.width() * 2 <= target.height() * 3 {
        // Room for a picture with its name under it.
        let high = target.height() * 2 / 5;
        return Rect::sized(target.left, target.bottom - high, target.width(), high);
    }
    let high = (target.height().min(label_height) * 3 / 5).max(1);
    Rect::sized(target.left, center.y - high / 2, target.width(), high)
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
    texts: Index,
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
                self.texts.add(text_of(rect, height));
            }
        }
        let alone = self.labels.rects.is_empty();
        let mut places = vec![None; items.len()];
        // The first ones to arrive keep a line for themselves.
        for bar in bars::bars_of(items) {
            for (&i, place) in bar
                .iter()
                .zip(self.line_up(&bar, items, screens).into_iter().flatten())
            {
                self.labels.cover(place);
                places[i] = Some(place);
            }
        }
        for mut group in groups_of(items) {
            group.retain(|&i| places[i].is_none());
            if group.is_empty() {
                continue;
            }
            let spot = self.shared_spot(&group, items, screens, None);
            let mut columns: Vec<(i32, Vec<usize>)> = Vec::new();
            for i in group {
                let left = items[i].0.left;
                match columns.iter_mut().find(|(at, _)| *at == left) {
                    Some((_, column)) => column.push(i),
                    None => columns.push((left, vec![i])),
                }
            }
            for (_, column) in columns {
                // The one against the edge may need another side, all of it.
                let spot = self.shared_spot(&column, items, screens, spot).or(spot);
                for i in column {
                    let (rect, size) = items[i];
                    places[i] = Some(self.place_one(rect, size, screens, spot));
                }
            }
        }
        let places: Vec<Rect> = places.into_iter().flatten().collect();
        // Out of room, looking for the best place for each one ends up hiding
        // some. The same place on every element may hide less.
        if alone && !self.full.is_empty() {
            let same = |&(rect, (width, height)): &(Rect, (i32, i32))| {
                let screen = screen_of(rect.center(), screens);
                Rect::sized(rect.left, rect.top - height / 5, width, height).moved_inside(&screen)
            };
            let plain: Vec<Rect> = items.iter().map(same).collect();
            let mut labels = Index::default();
            plain.iter().for_each(|&label| labels.cover(label));
            if labels.worst() < self.labels.worst() {
                self.labels = labels;
                return plain;
            }
        }
        places
    }

    /// The side that suits a whole group best, which is part of another one
    /// that already has its own.
    fn shared_spot(
        &self,
        group: &[usize],
        items: &[(Rect, (i32, i32))],
        screens: &[Rect],
        around: Option<usize>,
    ) -> Option<usize> {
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
                if around.is_some_and(|around| around != order) {
                    total += area / 2;
                }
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

    /// Whether a label beside its element is as close to the next one.
    fn is_halfway(&self, target: &Rect, spot: &Rect) -> bool {
        let gap = (target.left - spot.right).max(spot.left - target.right);
        let around = Rect::new(spot.left - gap * 2, spot.top, spot.right + gap * 2, spot.bottom);
        gap > 0
            && self.elements.shared(&around).any(|(i, _)| {
                let other = self.elements.rects[i].0;
                other != *target && !other.encloses(target)
            })
    }

    /// Lower is better; `None` when it would hide another label.
    fn cost(&self, target: Rect, spot: Rect, order: usize, label_area: i64) -> Option<i64> {
        let (over_labels, worst) = self.labels.overlap(&spot);
        if worst > MAX_COVER {
            return None;
        }
        let (over_elements, _) = self.elements.overlap(&spot);
        let own = target.intersect(&spot).area().min(over_elements);
        let foreign = over_elements - own;
        let mut cost = own / 4 + foreign;
        // Between two of them, it is the one it touches the most.
        if foreign > 0 && foreign * 3 >= own * 2 {
            cost += label_area / 2;
        }
        if self.misleads(&target, &spot) {
            cost += label_area;
        }
        if self.is_halfway(&target, &spot) {
            cost += label_area / 2;
        }
        let (over_texts, _) = self.texts.overlap(&spot);
        Some(over_labels * 12 + over_texts * 12 + cost + label_area * EFFORT[order] / 24)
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
mod tests;
