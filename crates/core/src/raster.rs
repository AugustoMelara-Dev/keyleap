//! A small software renderer: polygons and outlines of letters, with smooth
//! edges, into 32-bit pixels. The same code draws on Windows and on the page.

use crate::geometry::Rect;
use crate::glyphs;

/// Outlines in thousandths of the font size, y upwards from the baseline.
pub struct Glyph {
    pub character: char,
    pub advance: u16,
    pub outlines: &'static [&'static [(i16, i16)]],
}

/// `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Label,
    /// 600: what has to be read at a glance.
    Text,
    /// 400.
    Body,
    /// 700.
    Title,
}

impl Font {
    fn glyph(self, character: char) -> &'static Glyph {
        let table = match self {
            Font::Label => glyphs::LABEL,
            Font::Text => glyphs::TEXT,
            Font::Body => glyphs::BODY,
            Font::Title => glyphs::TITLE,
        };
        let find = |c: char| table.binary_search_by_key(&c, |g| g.character);
        // A sign we have no drawing for still takes its place.
        let index = find(character).or_else(|_| find('·')).unwrap_or(0);
        &table[index]
    }

    /// Whether every letter has its drawing.
    pub fn can_write(self, text: &str) -> bool {
        text.chars().all(|c| self.glyph(c).character == c)
    }

    pub fn width(self, text: &str, size: f32) -> f32 {
        let units: u32 = text.chars().map(|c| u32::from(self.glyph(c).advance)).sum();
        units as f32 * size / 1000.0
    }
}

/// A square of premultiplied `0xAARRGGBB`, the icon of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub side: i32,
    pub pixels: Vec<u32>,
}

/// Rows of premultiplied `0xAARRGGBB`, top to bottom, no padding.
pub struct Canvas<'a> {
    pub width: i32,
    pub height: i32,
    pub pixels: &'a mut [u32],
}

/// Vertical samples per pixel. Horizontal coverage is exact.
const ROWS: i32 = 5;

type Edge = ((f32, f32), (f32, f32));

impl Canvas<'_> {
    fn blend(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        let alpha = (coverage.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let pixel = &mut self.pixels[(y * self.width + x) as usize];
        let channel = |shift: u32| {
            let source = if shift == 24 {
                255
            } else {
                (color.0 >> shift) & 255
            };
            let below = (*pixel >> shift) & 255;
            ((source * alpha + below * (255 - alpha) + 127) / 255) << shift
        };
        *pixel = channel(0) | channel(8) | channel(16) | channel(24);
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        let inside = rect.intersect(&Rect::new(0, 0, self.width, self.height));
        if inside.is_empty() {
            return;
        }
        for y in inside.top..inside.bottom {
            let row = (y * self.width) as usize;
            let span = row + inside.left as usize..row + inside.right as usize;
            self.pixels[span].fill(0xFF00_0000 | color.0);
        }
    }

    /// Darkens what the canvas is over. Before anything else: it replaces.
    pub fn shade(&mut self, rect: Rect, part: i32) {
        let inside = rect.intersect(&Rect::new(0, 0, self.width, self.height));
        for y in inside.top..inside.bottom {
            let row = (y * self.width) as usize;
            let span = row + inside.left as usize..row + inside.right as usize;
            self.pixels[span].fill(((part * 255 / 100) as u32) << 24);
        }
    }

    /// Lets some of what is below show. `part` in percent.
    pub fn tint(&mut self, rect: Rect, color: Color, part: i32) {
        let inside = rect.intersect(&Rect::new(0, 0, self.width, self.height));
        for y in inside.top..inside.bottom {
            for x in inside.left..inside.right {
                self.blend(x, y, color, part as f32 / 100.0);
            }
        }
    }

    /// One pixel, `0x00RRGGBB`.
    pub fn set(&mut self, x: i32, y: i32, color: u32) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.pixels[(y * self.width + x) as usize] = 0xFF00_0000 | color;
        }
    }

    /// Draws an icon at the size of `place`, which may be another one:
    /// each pixel is the mean of what it covers.
    pub fn icon(&mut self, place: Rect, icon: &Icon) {
        let inside = place.intersect(&Rect::new(0, 0, self.width, self.height));
        let side = icon.side as usize;
        if inside.is_empty() || side == 0 || icon.pixels.len() < side * side {
            return;
        }
        let part = |at: i32, size: i32| {
            let from = (at * icon.side / size) as usize;
            let to = (((at + 1) * icon.side + size - 1) / size) as usize;
            from..to.clamp(from + 1, side)
        };
        for y in inside.top..inside.bottom {
            for x in inside.left..inside.right {
                let rows = part(y - place.top, place.height());
                let columns = part(x - place.left, place.width());
                let count = (rows.len() * columns.len()) as u32;
                let mut sums = [0u32; 4];
                for row in rows {
                    for &pixel in &icon.pixels[row * side + columns.start..row * side + columns.end] {
                        for (sum, byte) in sums.iter_mut().zip(pixel.to_le_bytes()) {
                            *sum += u32::from(byte);
                        }
                    }
                }
                let clear = 255 - sums[3] / count;
                let pixel = &mut self.pixels[(y * self.width + x) as usize];
                let mut below = pixel.to_le_bytes();
                for (byte, sum) in below.iter_mut().zip(sums) {
                    *byte = (sum / count + u32::from(*byte) * clear / 255).min(255) as u8;
                }
                *pixel = u32::from_le_bytes(below);
            }
        }
    }

    /// Fills closed outlines. Where they overlap, they add up.
    pub fn fill(&mut self, outlines: &[Vec<(f32, f32)>], color: Color) {
        let edges: Vec<Edge> = outlines
            .iter()
            .flat_map(|o| o.iter().copied().zip(o.iter().copied().cycle().skip(1)))
            .filter(|(a, b)| a.1 != b.1)
            .collect();
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for (a, b) in &edges {
            top = top.min(a.1.min(b.1));
            bottom = bottom.max(a.1.max(b.1));
            left = left.min(a.0.min(b.0));
            right = right.max(a.0.max(b.0));
        }
        let start = left.floor().max(0.0) as i32;
        let end = (right.ceil() as i32).min(self.width);
        if end <= start {
            return;
        }
        let first = (top.floor().max(0.0)) as i32;
        let last = (bottom.ceil() as i32).min(self.height);
        let mut coverage = vec![0f32; (end - start) as usize];
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for y in first..last {
            coverage.fill(0.0);
            for sample in 0..ROWS {
                let at = y as f32 + (sample as f32 + 0.5) / ROWS as f32;
                crossings.clear();
                for &(a, b) in &edges {
                    if (a.1 <= at) != (b.1 <= at) {
                        let x = a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0);
                        crossings.push((x, if b.1 > a.1 { 1 } else { -1 }));
                    }
                }
                crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut winding = 0;
                for pair in crossings.windows(2) {
                    winding += pair[0].1;
                    if winding != 0 {
                        cover(&mut coverage, pair[0].0 - start as f32, pair[1].0 - start as f32);
                    }
                }
            }
            for (x, &amount) in coverage.iter().enumerate() {
                if amount > 0.0 {
                    self.blend(start + x as i32, y, color, amount / ROWS as f32);
                }
            }
        }
    }

    /// Writes on a baseline and returns where the next letter would start.
    pub fn text(&mut self, font: Font, size: f32, (x, y): (f32, f32), text: &str, color: Color) -> f32 {
        let mut x = x;
        let unit = size / 1000.0;
        for character in text.chars() {
            let glyph = font.glyph(character);
            let place = |&(px, py): &(i16, i16)| (x + f32::from(px) * unit, y - f32::from(py) * unit);
            let outlines: Vec<Vec<_>> = glyph
                .outlines
                .iter()
                .map(|o| o.iter().map(place).collect())
                .collect();
            self.fill(&outlines, color);
            x += f32::from(glyph.advance) * unit;
        }
        x
    }
}

/// Adds how much of each pixel of a row lies between two points.
fn cover(coverage: &mut [f32], from: f32, to: f32) {
    let (from, to) = (from.max(0.0), to.min(coverage.len() as f32));
    if to <= from {
        return;
    }
    let (first, last) = (from as usize, (to.ceil() as usize).min(coverage.len()));
    for (x, amount) in coverage[first..last].iter_mut().enumerate() {
        let x = (first + x) as f32;
        *amount += to.min(x + 1.0) - from.max(x);
    }
}

/// A rectangle with its top left corner cut at 45 degrees and the others
/// rounded. With `cut` zero that corner is rounded too.
pub fn plate(left: f32, top: f32, right: f32, bottom: f32, cut: f32, radius: f32) -> Vec<(f32, f32)> {
    let corner = |cx: f32, cy: f32, quarter: f32| {
        (0..=4).map(move |step| {
            let angle = (quarter + step as f32 / 4.0) * std::f32::consts::FRAC_PI_2;
            (cx + radius * angle.cos(), cy + radius * angle.sin())
        })
    };
    let mut points = Vec::with_capacity(20);
    points.extend(corner(right - radius, bottom - radius, 0.0));
    points.extend(corner(left + radius, bottom - radius, 1.0));
    if cut == 0.0 {
        points.extend(corner(left + radius, top + radius, 2.0));
    } else {
        points.extend([(left, top + cut), (left + cut, top)]);
    }
    points.extend(corner(right - radius, top + radius, 3.0));
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(width: i32, height: i32, pixels: &mut Vec<u32>) -> Canvas<'_> {
        pixels.resize((width * height) as usize, 0);
        Canvas {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn half_a_pixel_gets_half_the_ink() {
        let mut pixels = Vec::new();
        let mut c = canvas(3, 1, &mut pixels);
        c.fill(
            &[vec![(0.5, 0.0), (2.0, 0.0), (2.0, 1.0), (0.5, 1.0)]],
            Color(0xFFFFFF),
        );
        assert_eq!(pixels, [0x8080_8080, 0xFFFF_FFFF, 0]);
    }

    #[test]
    fn an_icon_shrinks_to_the_mean_and_lets_the_page_show() {
        let mut pixels = vec![0xFFFF_FFFF; 4];
        let icon = Icon {
            side: 4,
            // Black on the left; on the right, one row in two is clear.
            pixels: [[0xFF00_0000u32; 2], [0xFF00_0000; 2], [0xFF00_0000; 2], [0; 2]]
                .concat()
                .repeat(2),
        };
        canvas(2, 2, &mut pixels).icon(Rect::new(0, 0, 2, 2), &icon);
        assert_eq!(pixels, [0xFF00_0000, 0xFF80_8080, 0xFF00_0000, 0xFF80_8080]);
    }

    #[test]
    fn nothing_is_drawn_when_nothing_is_left_inside() {
        let mut pixels = Vec::new();
        let mut c = canvas(10, 10, &mut pixels);
        c.fill_rect(Rect::new(12, 9, 11, 10), Color(0xFFFFFF));
        assert!(pixels.iter().all(|&pixel| pixel == 0));
    }

    #[test]
    fn a_plate_is_solid_except_for_its_cut() {
        for cut in [0.0, 6.0] {
            let mut pixels = Vec::new();
            let mut c = canvas(20, 20, &mut pixels);
            c.fill(&[plate(0.0, 0.0, 20.0, 20.0, cut, 3.0)], Color(0));
            let solid = |x: usize, y: usize| pixels[y * 20 + x] >> 24 == 255;
            assert!(solid(0, 10) && solid(10, 0) && solid(19, 10) && solid(10, 19) && solid(10, 10));
            assert_eq!(solid(2, 2), cut == 0.0);
        }
    }

    #[test]
    fn every_letter_of_an_alphabet_has_its_own_drawing() {
        for letter in 'A'..='Z' {
            let glyph = Font::Label.glyph(letter);
            assert_eq!(glyph.character, letter);
            assert!(!glyph.outlines.is_empty());
        }
    }

    #[test]
    fn letters_have_holes_and_drawing_outside_is_harmless() {
        let mut pixels = Vec::new();
        let mut c = canvas(40, 40, &mut pixels);
        c.text(Font::Label, 40.0, (8.0, 35.0), "O", Color(0));
        c.text(Font::Label, 40.0, (-20.0, -5.0), "OOOO", Color(0));
        assert_eq!(pixels[20 * 40 + 20] >> 24, 0, "the O is filled");
    }
}
