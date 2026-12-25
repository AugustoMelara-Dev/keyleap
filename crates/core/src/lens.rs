//! The chosen part of the grid, larger and in its place: its cells have room
//! for their letters and what is under them stays in sight.

use crate::geometry::Rect;
use crate::paint::{self, Palette};
use crate::raster::Canvas;

/// What the screen showed before anything of ours was on it.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub area: Rect,
    /// `0x00RRGGBB`, row by row.
    pub pixels: &'a [u32],
}

pub struct Lens {
    /// What it enlarges.
    area: Rect,
    /// Where it goes, with its border.
    pub place: Rect,
    border: i32,
    cells: Vec<Rect>,
}

/// At 100 %. A label takes the corner of a cell and leaves its middle free.
const CELL: i32 = 48;
const BORDER: i32 = 3;

impl Lens {
    /// `key` is what a letter takes. `cells` divide `area` completely.
    pub fn new(
        area: Rect,
        cells: impl Iterator<Item = Rect>,
        key: (i32, i32),
        screen: Rect,
        scale: i32,
    ) -> Self {
        let cells: Vec<Rect> = cells.collect();
        let (width, height) = (f64::from(area.width()), f64::from(area.height()));
        let border = (BORDER * scale / 100).max(1);
        let least = |side: fn(&Rect) -> i32| f64::from(cells.iter().map(side).min().unwrap_or(1).max(1));
        let wanted = |room: i32| f64::from((CELL * scale / 100).max(room));
        let zoom = (wanted(key.0) / least(Rect::width)).max(wanted(key.1) / least(Rect::height));
        let room = |side: i32| f64::from(side - border * 2);
        let zoom = zoom
            .min(room(screen.width()) / width)
            .min(room(screen.height()) / height)
            .max(1.0);
        let (wide, high) = (
            (width * zoom) as i32 + border * 2,
            (height * zoom) as i32 + border * 2,
        );
        let center = area.center();
        let place = Rect::sized(center.x - wide / 2, center.y - high / 2, wide, high).moved_inside(&screen);
        let inner = Rect::new(
            place.left + border,
            place.top + border,
            place.right - border,
            place.bottom - border,
        );
        let across = |x: i32| inner.left + (x - area.left) * inner.width() / area.width().max(1);
        let down = |y: i32| inner.top + (y - area.top) * inner.height() / area.height().max(1);
        let larger = |c: &Rect| Rect::new(across(c.left), down(c.top), across(c.right), down(c.bottom));
        let cells = cells.iter().map(larger).collect();
        Lens {
            area,
            place,
            border,
            cells,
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
        let place = shift(&self.place);
        canvas.fill_rect(place, palette.line);
        let by = (self.border / 3).max(1);
        canvas.fill_rect(
            Rect::new(
                place.left + by,
                place.top + by,
                place.right - by,
                place.bottom - by,
            ),
            palette.plate,
        );
        if let Some(picture) = under {
            self.enlarge(canvas, (left, top), picture);
        }
        for cell in &self.cells {
            paint::rule(canvas, shift(cell), 45, palette);
        }
        // Where the click lands.
        for cell in &self.cells {
            let center = shift(cell).center();
            let dot = |side: i32| Rect::sized(center.x - side / 2, center.y - side / 2, side, side);
            canvas.fill_rect(dot((6 * scale / 100).max(3)), palette.line);
            canvas.fill_rect(dot((4 * scale / 100).max(1)), palette.plate);
        }
    }

    /// Pixels as squares: what matters is where each thing is.
    fn enlarge(&self, canvas: &mut Canvas<'_>, (left, top): (i32, i32), picture: Picture<'_>) {
        let by = self.border;
        let (width, height) = (self.place.width() - by * 2, self.place.height() - by * 2);
        for y in 0..height {
            let from_y = self.area.top + y * self.area.height() / height - picture.area.top;
            for x in 0..width {
                let from_x = self.area.left + x * self.area.width() / width - picture.area.left;
                if (0..picture.area.width()).contains(&from_x) && (0..picture.area.height()).contains(&from_y)
                {
                    let pixel = picture.pixels[(from_y * picture.area.width() + from_x) as usize];
                    canvas.set(
                        self.place.left + by + x - left,
                        self.place.top + by + y - top,
                        pixel,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::DARK;

    #[test]
    fn it_shows_what_is_under_each_letter() {
        let screen = Rect::new(-1920, 0, 0, 1080);
        // Each pixel says where it is.
        let pixels: Vec<u32> = (0..1920 * 1080).collect();
        let area = Rect::new(-1920, 1050, -1880, 1080);
        let halves = [
            Rect::new(-1920, 1050, -1900, 1080),
            Rect::new(-1900, 1050, -1880, 1080),
        ];
        let lens = Lens::new(area, halves.into_iter(), (17, 20), screen, 100);
        assert!(screen.encloses(&lens.place));
        let (width, height) = (lens.place.width(), lens.place.height());
        let mut drawn = vec![0; (width * height) as usize];
        let mut canvas = Canvas {
            width,
            height,
            pixels: &mut drawn,
        };
        let picture = Picture {
            area: screen,
            pixels: &pixels,
        };
        lens.draw(
            &mut canvas,
            (lens.place.left, lens.place.top),
            &DARK,
            100,
            Some(picture),
        );
        for (cell, real) in lens.cells.iter().zip(halves) {
            // A third of the way in: apart from the lines and the dot.
            let at = |r: &Rect| (r.left + r.width() / 3, r.top + r.height() / 3);
            let ((x, y), (real_x, real_y)) = (at(cell), at(&real));
            let shown = drawn[((y - lens.place.top) * width + x - lens.place.left) as usize] & 0xFF_FFFF;
            let (from_x, from_y) = (shown as i32 % 1920 - 1920, shown as i32 / 1920);
            assert!((from_x - real_x).abs() <= 1 && (from_y - real_y).abs() <= 1);
        }
    }
}
