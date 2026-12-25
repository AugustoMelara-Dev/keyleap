//! The chosen part of the grid, larger and in its place: its cells have room
//! for their letters and what is under them stays in sight.

use crate::geometry::{Rect, Screen};
use crate::paint::{self, Palette};
use crate::raster::{Canvas, Color};

/// What the screen showed before anything of ours was on it.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub area: Rect,
    /// `0x00RRGGBB`, row by row.
    pub pixels: &'a [u32],
}

pub struct Lens {
    /// The part that its cells divide.
    area: Rect,
    /// Where it goes, with its border. The same in every step.
    pub place: Rect,
    border: i32,
    /// Equal on screen, whatever the rounding of the real ones.
    cells: Vec<Rect>,
    /// Pixels here for each real one, across and down.
    zoom: (f32, f32),
    /// The next letter clicks.
    last: bool,
}

/// At 100 %. The longest side, unless its cells need more.
const SIDE: i32 = 360;
/// A label takes the corner of a cell and leaves its middle free.
const CELL: i32 = 48;
const BORDER: i32 = 3;
/// How much of what is not being chosen the shade takes away, in percent.
pub const SHADE: i32 = 30;

impl Lens {
    /// `block` is the cell chosen on the first screen, and `cells` divide
    /// `area` completely. `key` is what a letter takes.
    pub fn new(block: Rect, area: Rect, cells: &[Rect], key: (i32, i32), last: bool, on: Screen) -> Self {
        let columns = cells.iter().filter(|cell| cell.top == area.top).count().max(1) as i32;
        let rows = (cells.len() as i32 / columns).max(1);
        let border = (BORDER * on.scale / 100).max(1);
        let room = |side: i32| (side - border * 2) as f32;
        let (width, height) = (area.width().max(1) as f32, area.height().max(1) as f32);
        let longest = block.width().max(block.height()).max(1) as f32;
        let whole = (SIDE * on.scale / 100) as f32 / longest;
        // As the block is, with room for a letter in each cell.
        let side = |length: i32, count: i32, key: i32, screen: i32| {
            let long = ((length as f32 * whole) as i32).max(count * key) + border * 2;
            long.min(screen)
        };
        let wide = side(block.width(), columns, key.0, on.area.width());
        let high = side(block.height(), rows, key.1, on.area.height());
        let center = block.center();
        let place = Rect::sized(center.x - wide / 2, center.y - high / 2, wide, high).moved_inside(&on.area);

        // Around the area there is some of what surrounds it, if there is room.
        let needed = |key: i32| (CELL * on.scale / 100).max(key) as f32;
        let needed = (needed(key.0) * columns as f32 / width).max(needed(key.1) * rows as f32 / height);
        let most = (room(wide) / width).min(room(high) / height);
        let zoom = needed.max(whole).min(most);
        let cell = |length: f32, count: i32, key: i32, side: i32| {
            let most = room(side) as i32 / count;
            ((length * zoom / count as f32) as i32).max(key).min(most).max(1)
        };
        let across = cell(width, columns, key.0, wide);
        let down = cell(height, rows, key.1, high);
        let left = place.left + (wide - across * columns) / 2;
        let top = place.top + (high - down * rows) / 2;
        let place_of = |i: i32| {
            Rect::sized(
                left + i % columns * across,
                top + i / columns * down,
                across,
                down,
            )
        };
        Lens {
            area,
            place,
            border,
            cells: (0..cells.len() as i32).map(place_of).collect(),
            zoom: ((across * columns) as f32 / width, (down * rows) as f32 / height),
            last,
        }
    }

    /// Where the letter of each cell goes, in the same order.
    pub fn keys(&self, (width, height): (i32, i32)) -> impl Iterator<Item = Rect> {
        let inset = self.border;
        self.cells.iter().map(move |cell| {
            let (x, y) = (cell.width() - width, cell.height() - height);
            Rect::sized(
                cell.left + inset.min(x / 2).max(0),
                cell.top + inset.min(y / 2).max(0),
                width,
                height,
            )
        })
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        (left, top): (i32, i32),
        palette: &Palette,
        scale: i32,
        under: Option<Picture<'_>>,
    ) {
        let shift = |r: &Rect| Rect::new(r.left - left, r.top - top, r.right - left, r.bottom - top);
        let inner = |r: Rect, by: i32| Rect::new(r.left + by, r.top + by, r.right - by, r.bottom - by);
        let place = shift(&self.place);
        canvas.fill_rect(place, palette.line);
        canvas.fill_rect(inner(place, (self.border / 3).max(1)), palette.plate);
        if let Some(picture) = under {
            self.enlarge(canvas, (left, top), picture);
        }
        // What only surrounds the area steps back.
        let inside = inner(place, self.border);
        let cells = self.cells.iter().map(shift);
        let cells = cells
            .reduce(|a, b| Rect::new(a.left, a.top, b.right, b.bottom))
            .unwrap_or_default();
        for around in [
            Rect::new(inside.left, inside.top, inside.right, cells.top),
            Rect::new(inside.left, cells.bottom, inside.right, inside.bottom),
            Rect::new(inside.left, cells.top, cells.left, cells.bottom),
            Rect::new(cells.right, cells.top, inside.right, cells.bottom),
        ] {
            canvas.tint(around, Color(0), SHADE);
        }
        for cell in &self.cells {
            paint::rule(canvas, shift(cell), 45, palette);
        }
        // Where the click lands. In the accent when the next key is the click.
        let heart = if self.last { palette.accent } else { palette.plate };
        for cell in &self.cells {
            let center = shift(cell).center();
            let dot = |side: i32| Rect::sized(center.x - side / 2, center.y - side / 2, side, side);
            canvas.fill_rect(dot((8 * scale / 100).max(4)), palette.line);
            canvas.fill_rect(dot((6 * scale / 100).max(2)), palette.plate);
            canvas.fill_rect(dot((4 * scale / 100).max(2)), heart);
        }
    }

    /// Smooth, so that a word stays a word.
    fn enlarge(&self, canvas: &mut Canvas<'_>, (left, top): (i32, i32), picture: Picture<'_>) {
        let Some(first) = self.cells.first() else {
            return;
        };
        let by = self.border;
        let (width, height) = (self.place.width() - by * 2, self.place.height() - by * 2);
        let columns: Vec<Sample> = (0..width)
            .map(|x| {
                let real = (self.place.left + by + x - first.left) as f32 + 0.5;
                let from = self.area.left - picture.area.left;
                Sample::at(from as f32 + real / self.zoom.0, picture.area.width())
            })
            .collect();
        // One row of the picture is needed for several of ours.
        let mut wide: Vec<(i32, Vec<[f32; 3]>)> = Vec::new();
        for y in 0..height {
            let real = (self.place.top + by + y - first.top) as f32 + 0.5;
            let from = self.area.top - picture.area.top;
            let row = Sample::at(from as f32 + real / self.zoom.1, picture.area.height());
            if !row.inside {
                continue;
            }
            wide.retain(|(at, _)| row.from.contains(at));
            for at in row.from {
                if !wide.iter().any(|(known, _)| *known == at) {
                    wide.push((at, picture.stretched(at, &columns)));
                }
            }
            let rows = row.from.map(|at| wide.iter().find(|(known, _)| *known == at));
            for x in (0..columns.len()).filter(|&x| columns[x].inside) {
                let mut color = 0;
                for channel in 0..3 {
                    let parts = rows.iter().zip(row.weights);
                    let sum: f32 = parts
                        .map(|(r, w)| r.map_or(0.0, |(_, r)| r[x][channel] * w))
                        .sum();
                    color = color << 8 | sum.clamp(0.0, 255.0).round() as u32;
                }
                canvas.set(
                    self.place.left + by + x as i32 - left,
                    self.place.top + by + y - top,
                    color,
                );
            }
        }
    }
}

/// The four neighbours of a place between pixels, and how much of each.
struct Sample {
    from: [i32; 4],
    weights: [f32; 4],
    inside: bool,
}

impl Sample {
    /// A curve through the four of them (Catmull-Rom).
    fn at(place: f32, length: i32) -> Self {
        let before = (place - 0.5).floor();
        let t = place - 0.5 - before;
        let (t2, t3) = (t * t, t * t * t);
        Sample {
            from: [-1, 0, 1, 2].map(|i| (before as i32 + i).clamp(0, (length - 1).max(0))),
            weights: [
                (-t + 2.0 * t2 - t3) / 2.0,
                (2.0 - 5.0 * t2 + 3.0 * t3) / 2.0,
                (t + 4.0 * t2 - 3.0 * t3) / 2.0,
                (t3 - t2) / 2.0,
            ],
            inside: place >= 0.0 && place < length as f32,
        }
    }
}

impl Picture<'_> {
    /// One row, as wide as `columns` say.
    fn stretched(&self, row: i32, columns: &[Sample]) -> Vec<[f32; 3]> {
        let start = (row * self.area.width()) as usize;
        let color = |sample: &Sample| {
            let mut sum = [0.0; 3];
            for (from, weight) in sample.from.iter().zip(sample.weights) {
                let pixel = self.pixels.get(start + *from as usize).copied().unwrap_or(0);
                for (channel, shift) in [16, 8, 0].into_iter().enumerate() {
                    sum[channel] += (pixel >> shift & 255) as f32 * weight;
                }
            }
            sum
        };
        columns.iter().map(color).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::DARK;

    const SCREEN: Screen = Screen {
        area: Rect::new(-1920, 0, 0, 1080),
        scale: 100,
    };
    /// What `Grid` makes of a cell in the corner of that screen.
    const BLOCK: Rect = Rect::new(-1920, 960, -1800, 1080);

    fn cells(area: Rect) -> Vec<Rect> {
        let edge = |from: i32, size: i32, i: i32, n: i32| from + size * i / n;
        let across = |i| edge(area.left, area.width(), i, 4);
        let down = |i| edge(area.top, area.height(), i, 3);
        let places = (0..12).map(|i| (i % 4, i / 4));
        places
            .map(|(x, y)| Rect::new(across(x), down(y), across(x + 1), down(y + 1)))
            .collect()
    }

    fn steps() -> [(Rect, Vec<Rect>, Lens); 2] {
        let second = cells(BLOCK)[9];
        [BLOCK, second].map(|area| {
            let cells = cells(area);
            let last = area != BLOCK;
            let lens = Lens::new(BLOCK, area, &cells, (17, 20), last, SCREEN);
            (area, cells, lens)
        })
    }

    #[test]
    fn it_stays_in_its_place_and_its_cells_are_equal() {
        let [(.., first), (.., second)] = steps();
        assert_eq!(first.place, second.place);
        assert!(SCREEN.area.encloses(&first.place));
        for lens in [first, second] {
            let size = |r: &Rect| (r.width(), r.height());
            assert!(lens.cells.iter().all(|c| size(c) == size(&lens.cells[0])));
            assert!(lens.cells.iter().all(|c| lens.place.encloses(c)));
            assert!(lens.cells[0].width() >= 40 && lens.cells[0].height() >= 40);
        }
    }

    #[test]
    fn it_shows_what_is_under_each_letter() {
        // Each pixel says where it is, in colours that change little by little.
        let color = |i: i32| ((i % 1920 % 240) << 16 | (i / 1920 - 900).max(0) << 8) as u32;
        let pixels: Vec<u32> = (0..1920 * 1080).map(color).collect();
        for (_, reals, lens) in steps() {
            let (width, height) = (lens.place.width(), lens.place.height());
            let mut drawn = vec![0; (width * height) as usize];
            let mut canvas = Canvas {
                width,
                height,
                pixels: &mut drawn,
            };
            let picture = Picture {
                area: SCREEN.area,
                pixels: &pixels,
            };
            let origin = (lens.place.left, lens.place.top);
            lens.draw(&mut canvas, origin, &DARK, 100, Some(picture));
            for (cell, real) in lens.cells.iter().zip(reals) {
                // A third of the way in: apart from the lines and the dot.
                let at = |r: &Rect| (r.left + r.width() / 3, r.top + r.height() / 3);
                let ((x, y), (real_x, real_y)) = (at(cell), at(&real));
                let shown = drawn[((y - lens.place.top) * width + x - lens.place.left) as usize];
                let (from_x, from_y) = ((shown >> 16 & 255) as i32 - 1920, (shown >> 8 & 255) as i32 + 900);
                assert!(
                    (from_x - real_x).abs() <= 1 && (from_y - real_y).abs() <= 1,
                    "{real:?} shows {from_x}, {from_y}"
                );
            }
        }
    }
}
