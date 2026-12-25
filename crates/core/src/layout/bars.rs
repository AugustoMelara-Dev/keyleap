//! Bars: buttons of any size, side by side, with less room between them than a
//! label needs. One by one, their labels end up at many heights and nobody can
//! tell whose they are. Here they share one line and only slide along it.

use super::{Layout, screen_of, text_of};
use crate::geometry::Rect;

type Item = (Rect, (i32, i32));

/// Fewer than these are easy to tell apart anyway.
const ENOUGH: usize = 4;

/// Crowded rows, each from left to right.
pub(super) fn bars_of(items: &[Item]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].0.height() <= items[i].1.1 * 5 / 2)
        .collect();
    order.sort_by_key(|&i| (items[i].0.center().y, items[i].0.left));
    let mut bars = Vec::new();
    while let Some(&first) = order.first() {
        let (rect, (_, height)) = items[first];
        let same = |&i: &usize| items[i].0.center().y - rect.center().y <= height / 4;
        let mut row: Vec<usize> = order.iter().copied().take_while(same).collect();
        order.drain(..row.len());
        row.sort_by_key(|&i| items[i].0.left);
        // A field with buttons inside is behind them, and has room elsewhere.
        let holds = |i: usize, other: usize| i != other && items[i].0.encloses(&items[other].0);
        let whole = row.clone();
        row.retain(|&i| {
            items[i].0.width() <= items[i].1.0 * 9 / 2 || !whole.iter().any(|&other| holds(i, other))
        });
        let gap = |a: usize, b: usize| items[b].0.left - items[a].0.right;
        for bar in row.chunk_by(|&a, &b| gap(a, b) < items[b].1.0 * 4) {
            let tight = |pair: &[usize]| gap(pair[0], pair[1]) <= items[pair[1]].1.0;
            if bar.len() >= ENOUGH && bar.windows(2).filter(|pair| tight(pair)).count() * 2 >= bar.len() {
                bars.push(bar.to_vec());
            }
        }
    }
    bars
}

impl Layout {
    /// The labels of a bar, all under it or all over it, or nothing when a line
    /// would hide words, touch another label or leave one far from its button.
    pub(super) fn line_up(&self, bar: &[usize], items: &[Item], screens: &[Rect]) -> Option<Vec<Rect>> {
        let of = |i: usize| (items[i].0, text_of(items[i].0, items[i].1.1));
        let height = bar.iter().map(|&i| items[i].1.1).max()?;
        let (least, most) = (height / 10, height * 2 / 5);
        let bottom = bar.iter().map(|&i| of(i).0.bottom).max()?;
        let words = bar.iter().map(|&i| of(i).1.bottom).max()?;
        let under = words.clamp(bottom - height * 3 / 5, bottom - least);
        let top = bar.iter().map(|&i| of(i).0.top).min()?;
        let words = bar.iter().map(|&i| of(i).1.top).min()?;
        let over = words.clamp(top + least, top + most) - height;

        let screen = screen_of(items[bar[0]].0.center(), screens);
        let wanted = bar.iter().map(|&i| {
            let (rect, (width, _)) = items[i];
            let wide = rect.width() * 2 > width * 9;
            if wide {
                rect.left + height / 4
            } else {
                rect.center().x - width / 2
            }
        });
        let mut order: Vec<(i32, usize)> = wanted.zip(bar.iter().copied()).collect();
        order.sort_by_key(|&(x, i)| (x, items[i].0.left));
        [height / 10, 0].into_iter().find_map(|space| {
            let places = spread(
                &order,
                |i| items[i].1.0 + space,
                (screen.left, screen.right + space),
            );
            // The side where they cover less of what is not theirs.
            let sides = [under, over].into_iter().filter_map(|y| {
                let mut line = vec![Rect::default(); bar.len()];
                let mut foreign = 0;
                for (&(_, i), &x) in order.iter().zip(&places) {
                    let (target, (width, own)) = items[i];
                    let label = Rect::sized(x, y, width, own);
                    let middle = label.center().x;
                    let near = target.left - width / 4 <= middle && middle <= target.right + width / 4;
                    let clear = self.labels.overlap(&label).0 == 0
                        && self.texts.overlap(&label).0 * 10 <= label.area();
                    if !near || !clear || !screen.encloses(&label) || self.misleads(&target, &label) {
                        return None;
                    }
                    foreign += self.elements.overlap(&label).0 - target.intersect(&label).area();
                    line[bar.iter().position(|&b| b == i)?] = label;
                }
                Some((foreign, line))
            });
            sides.min_by_key(|side| side.0).map(|side| side.1)
        })
    }
}

/// Moves each one as little as it takes for none to touch the next: the ones
/// that do become a block, which stays centred on what its members wanted.
fn spread(order: &[(i32, usize)], width: impl Fn(usize) -> i32, (left, right): (i32, i32)) -> Vec<i32> {
    // Each block: where it starts, the sum of what they wanted, how many, how wide.
    let mut blocks: Vec<(i64, i64, i32)> = Vec::new();
    let start = |&(sum, count, _): &(i64, i64, i32)| sum.div_euclid(count) as i32;
    for &(x, i) in order {
        let mut last = (i64::from(x), 1, width(i));
        while let Some(before) = blocks.last().copied() {
            if start(&before) + before.2 <= start(&last) {
                break;
            }
            blocks.pop();
            let sum = before.0 + last.0 - i64::from(before.2) * last.1;
            last = (sum, before.1 + last.1, before.2 + last.2);
        }
        blocks.push(last);
    }
    let mut places = Vec::with_capacity(order.len());
    for block in &blocks {
        let mut x = start(block);
        for &(_, i) in order.iter().skip(places.len()).take(block.1 as usize) {
            places.push(x);
            x += width(i);
        }
    }
    let mut limit = right;
    for (place, &(_, i)) in places.iter_mut().zip(order).rev() {
        *place = (*place).min(limit - width(i));
        limit = *place;
    }
    let mut limit = left;
    for (place, &(_, i)) in places.iter_mut().zip(order) {
        *place = (*place).max(limit);
        limit = *place + width(i);
    }
    places
}
