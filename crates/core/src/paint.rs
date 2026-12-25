//! What a label, the search line, the grid and the notices look like. The
//! numbers come from docs/design.md.

use crate::geometry::Rect;
use crate::name::initial;
use crate::raster::{Canvas, Color, Font, plate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub line: Color,
    pub plate: Color,
    pub letter: Color,
    pub typed: Color,
    /// Always the same meaning: your next key acts here.
    pub accent: Color,
    pub on_accent: Color,
    /// In pixels at 100 %. High contrast draws it thicker.
    pub line_width: i32,
}

pub const DARK: Palette = Palette {
    line: Color(0xFFFFFF),
    plate: Color(0x16171A),
    letter: Color(0xFFFFFF),
    typed: Color(0x8B8F97),
    accent: Color(0xFF3D85),
    on_accent: Color(0x16171A),
    line_width: 1,
};

pub const LIGHT: Palette = Palette {
    line: Color(0x16171A),
    plate: Color(0xFFFFFF),
    letter: Color(0x16171A),
    typed: Color(0x70747C),
    accent: Color(0xFF3D85),
    on_accent: Color(0x16171A),
    line_width: 1,
};

/// At 100 %. The session places labels with these same sizes.
pub const LABEL_HEIGHT: i32 = 20;
pub const LABEL_PADDING: i32 = 4;
pub const LETTER_WIDTH: i32 = 9;

/// Something needs the person. Not the accent, which means the next key.
const WARNING: Color = Color(0xFFB224);

const CUT: f32 = 7.0;
const RADIUS: f32 = 3.5;
const LETTER_SIZE: f32 = 15.0;
/// The capitals are this tall, in thousandths of the size.
const CAPITAL: f32 = 0.668;

/// Draws a label in `place`. `scale` in percent.
pub fn label(canvas: &mut Canvas<'_>, place: Rect, text: &str, typed: usize, scale: i32, palette: &Palette) {
    let clicks = text.chars().count() == typed + 1;
    key(canvas, place, text, typed, clicks, scale, palette);
}

/// The same, for a letter that may lead to more letters: `clicks` says whether
/// the next one is the last.
pub fn key(
    canvas: &mut Canvas<'_>,
    place: Rect,
    text: &str,
    typed: usize,
    clicks: bool,
    scale: i32,
    palette: &Palette,
) {
    // With a contrast theme every button is a white line on black, or the other
    // way round. A label is the opposite: solid, with the letters cut out.
    let solid = Palette {
        line: palette.plate,
        plate: palette.letter,
        letter: palette.plate,
        ..*palette
    };
    let palette = if palette.line_width > 1 && typed == 0 {
        &solid
    } else {
        palette
    };
    let s = scale as f32 / 100.0;
    let px = |value: f32| (value * s).round().max(1.0);
    let line = px(palette.line_width as f32);
    let (left, top) = (place.left as f32, place.top as f32);
    let (right, bottom) = (place.right as f32, place.bottom as f32);
    let (cut, radius) = (px(CUT), RADIUS * s);
    canvas.fill(&[plate(left, top, right, bottom, cut, radius)], palette.line);
    // Keeps the line as thick along the cut as on the sides.
    let inner_cut = cut - line * 0.586;
    let inner_radius = (radius - line).max(0.0);
    let inner = |from: f32, cut: f32| plate(from, top + line, right - line, bottom - line, cut, inner_radius);
    canvas.fill(&[inner(left + line, inner_cut)], palette.plate);

    let count = text.chars().count();
    let remaining = count.saturating_sub(typed);
    let advance = (LETTER_WIDTH as f32 * s).round();
    let padding = (LABEL_PADDING as f32 * s).round();
    if remaining == 1 && typed > 0 {
        let from = left + padding + advance * typed as f32;
        let block = plate(from, top + line, right - line, bottom - line, 0.0, inner_radius);
        // Square on the inside, round where the label is.
        let half = from + inner_radius;
        let square = vec![
            (from, top + line),
            (half, top + line),
            (half, bottom - line),
            (from, bottom - line),
        ];
        canvas.fill(&[block], palette.accent);
        canvas.fill(&[square], palette.accent);
    }
    if clicks {
        let leg = cut - px(0.5);
        let tip = vec![(left, top), (left + leg, top), (left, top + leg)];
        canvas.fill(&[tip], palette.accent);
    }

    let size = LETTER_SIZE * s;
    let capital = (size * CAPITAL).round();
    // Away from the exact line, where rounding would draw the same letter in
    // two ways depending on its place.
    let baseline = top + ((bottom - top - capital) / 2.0).floor() + capital - 0.01;
    let mut letter = [0u8; 4];
    for (i, character) in text.chars().enumerate() {
        let character = character.to_ascii_uppercase().encode_utf8(&mut letter);
        let slack = advance - Font::Label.width(character, size);
        let x = left + padding + advance * i as f32 + slack / 2.0;
        let color = if i < typed {
            palette.typed
        } else if remaining == 1 && typed > 0 {
            palette.on_accent
        } else {
            palette.letter
        };
        canvas.text(Font::Label, size, (x, baseline), character, color);
    }
}

/// What the tray icon says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    On,
    Paused,
    Problem,
}

/// The label as an icon, `size` pixels wide and high. States differ in shape
/// and fill, not only in colour.
pub fn icon(canvas: &mut Canvas<'_>, size: i32, mark: Mark, palette: &Palette) {
    let s = size as f32;
    let unit = s / 16.0;
    let (cut, line) = ((6.5 * unit).round(), unit.round().max(1.0));
    let radius = 2.5 * unit;
    let outer = plate(0.0, 0.0, s, s, cut, radius);
    // Whole pixels, or the inside of the line turns grey.
    let bold = (line * 1.5).round();
    // A contrast theme may paint the wall behind with our own colour.
    let contrast = palette.line_width > 1;
    let ink = if contrast { palette.line } else { palette.plate };
    match mark {
        Mark::On => canvas.fill(&[outer], palette.plate),
        Mark::Problem => canvas.fill(&[outer], if contrast { palette.line } else { WARNING }),
        Mark::Paused => {
            let mut hole = plate(
                bold,
                bold,
                s - bold,
                s - bold,
                cut - bold * 0.586,
                (radius - bold).max(0.0),
            );
            // The other way round, so that it takes away.
            hole.reverse();
            canvas.fill(&[outer, hole], ink);
            for x in [5.5, 9.0] {
                let left = (x * unit).round() as i32;
                let (top, bottom) = ((5.0 * unit).round() as i32, (12.0 * unit).round() as i32);
                let width = (2.0 * unit).round() as i32;
                canvas.fill_rect(Rect::new(left, top, left + width, bottom), ink);
            }
        }
    }
    let (sign, ink) = match mark {
        Mark::On => (initial(), palette.letter),
        Mark::Problem if contrast => ("!", palette.plate),
        Mark::Problem => ("!", DARK.plate),
        Mark::Paused => return,
    };
    if mark == Mark::On && contrast {
        let inner = plate(
            line,
            line,
            s - line,
            s - line,
            cut - line * 0.586,
            (radius - line).max(0.0),
        );
        canvas.fill(&[plate(0.0, 0.0, s, s, cut, radius)], palette.line);
        canvas.fill(&[inner], palette.plate);
    }
    if mark == Mark::On {
        let leg = cut - (0.5 * unit).round();
        canvas.fill(&[vec![(0.0, 0.0), (leg, 0.0), (0.0, leg)]], palette.accent);
    }
    let letter = 14.0 * unit;
    let capital = (letter * CAPITAL).round();
    let x = (s - Font::Label.width(sign, letter)) / 2.0 + 0.5 * unit;
    let y = ((s - capital) / 2.0 + unit).round() + capital - unit * 0.5;
    canvas.text(Font::Label, letter, (x, y.round()), sign, ink);
}

/// The four sides of a rectangle, `width` thick, inwards.
fn sides(canvas: &mut Canvas<'_>, r: Rect, width: i32, color: Color) {
    canvas.fill_rect(Rect::new(r.left, r.top, r.right, r.top + width), color);
    canvas.fill_rect(Rect::new(r.left, r.bottom - width, r.right, r.bottom), color);
    canvas.fill_rect(Rect::new(r.left, r.top, r.left + width, r.bottom), color);
    canvas.fill_rect(Rect::new(r.right - width, r.top, r.right, r.bottom), color);
}

/// Around an element. The chosen one gets the accent: your next key acts here.
pub fn frame(canvas: &mut Canvas<'_>, rect: Rect, chosen: bool, scale: i32, palette: &Palette) {
    let line = (palette.line_width * scale / 100).max(1);
    let inner = |by: i32| Rect::new(rect.left + by, rect.top + by, rect.right - by, rect.bottom - by);
    if chosen {
        sides(canvas, rect, line * 3, palette.accent);
        sides(canvas, inner(line * 3), line, palette.plate);
        return;
    }
    // Only its corners: a page full of matches is still a page.
    let long = (9 * scale / 100)
        .min(rect.width() / 3)
        .min(rect.height() / 2)
        .max(1);
    let thick = (2 * scale / 100).max(1) + line * 2;
    // In a contrast theme the borders of every button are like its letters.
    let (halo, ink) = if palette.line_width > 1 {
        (palette.plate, palette.accent)
    } else {
        (palette.line, palette.plate)
    };
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let corner = |by: i32| {
            let (long, thick) = (long + line - by, thick - by * 2);
            let left = |size: i32| {
                if x == 0 {
                    rect.left + by
                } else {
                    rect.right - by - size
                }
            };
            let top = |size: i32| {
                if y == 0 {
                    rect.top + by
                } else {
                    rect.bottom - by - size
                }
            };
            let across = Rect::sized(left(long - by), top(thick), long - by, thick);
            let down = Rect::sized(left(thick), top(long - by), thick, long - by);
            [across, down]
        };
        for part in corner(0) {
            canvas.fill_rect(part, halo);
        }
        for part in corner(line) {
            canvas.fill_rect(part, ink);
        }
    }
}

/// The edges of a grid cell: a light and a dark pixel side by side, so that one
/// of them shows on any background. Neighbours draw the other half. `part` in
/// percent: the lines guide, and what is below matters more.
pub fn rule(canvas: &mut Canvas<'_>, r: Rect, part: i32, palette: &Palette) {
    // In a contrast theme the borders of every button are like its letters.
    let contrast = palette.line_width > 1;
    let light = if contrast { palette.accent } else { palette.letter };
    let dark = palette.plate;
    canvas.tint(Rect::new(r.left, r.top, r.right, r.top + 1), light, part);
    canvas.tint(Rect::new(r.left, r.bottom - 1, r.right, r.bottom), dark, part);
    canvas.tint(Rect::new(r.left, r.top, r.left + 1, r.bottom), light, part);
    canvas.tint(Rect::new(r.right - 1, r.top, r.right, r.bottom), dark, part);
}

/// One line of text in a box: the search line and the notices.
#[derive(Default)]
pub struct Bar {
    pub text: String,
    /// Quieter, on the right.
    pub aside: String,
    /// The key that acts now, drawn as one, at the end.
    pub key: &'static str,
    pub cursor: bool,
}

const BAR_TEXT: f32 = 16.0;
const KEY_TEXT: f32 = 14.0;

impl Bar {
    pub fn size(&self, scale: i32) -> (i32, i32) {
        let s = scale as f32 / 100.0;
        let mut width = 28.0 * s + Font::Text.width(&self.text, BAR_TEXT * s);
        if !self.aside.is_empty() {
            width += 24.0 * s + Font::Text.width(&self.aside, BAR_TEXT * s);
        }
        if !self.key.is_empty() {
            width += 10.0 * s + self.key_width(s);
        }
        // A place to write keeps its size: it does not dance with each letter.
        let least = if self.cursor { 280.0 * s } else { 0.0 };
        (width.max(least).ceil() as i32, (40 * scale + 50) / 100)
    }

    fn key_width(&self, s: f32) -> f32 {
        (16.0 * s + Font::Text.width(self.key, KEY_TEXT * s)).round()
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>, place: Rect, scale: i32, palette: &Palette) {
        let s = scale as f32 / 100.0;
        let line = (palette.line_width as f32 * s).round().max(1.0);
        let (l, t) = (place.left as f32, place.top as f32);
        let (r, b) = (place.right as f32, place.bottom as f32);
        let (cut, radius) = ((10.0 * s).round(), 5.0 * s);
        canvas.fill(&[plate(l, t, r, b, cut, radius)], palette.line);
        let inner = plate(
            l + line,
            t + line,
            r - line,
            b - line,
            cut - line * 0.586,
            radius - line,
        );
        canvas.fill(&[inner], palette.plate);
        let size = BAR_TEXT * s;
        let baseline = t + ((b - t) / 2.0 + size * 0.34).round();
        let end = canvas.text(
            Font::Text,
            size,
            (l + 14.0 * s, baseline),
            &self.text,
            palette.letter,
        );
        if self.cursor {
            let x = end.round() as i32 + 1;
            let (width, height) = ((2.0 * s).round() as i32, (20.0 * s) as i32);
            let top = place.top + (place.height() - height) / 2;
            canvas.fill_rect(Rect::sized(x, top, width, height), palette.accent);
        }
        // A contrast theme has no quieter colour: it has a colour for each use.
        let quiet = if palette.line_width > 1 {
            palette.letter
        } else {
            palette.typed
        };
        let mut end = r - 14.0 * s;
        if !self.key.is_empty() {
            end = r - 9.0 * s;
            let left = (end - self.key_width(s)).round();
            let (top, bottom) = (t + (9.0 * s).round(), b - (9.0 * s).round());
            let (cut, radius) = ((6.0 * s).round(), 3.0 * s);
            canvas.fill(&[plate(left, top, end, bottom, cut, radius)], quiet);
            let (top, bottom) = (top + line, bottom - line);
            let cut = cut - line * 0.586;
            let inside = plate(left + line, top, end - line, bottom, cut, radius - line);
            canvas.fill(&[inside], palette.plate);
            let at = (left + 8.0 * s, baseline - s.round());
            canvas.text(Font::Text, KEY_TEXT * s, at, self.key, palette.letter);
            end = left - 10.0 * s;
        }
        if !self.aside.is_empty() {
            let x = end - Font::Text.width(&self.aside, size);
            canvas.text(Font::Text, size, (x, baseline), &self.aside, quiet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((color.0 >> shift) & 255) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_passes_aa_on_its_own_fill() {
        for palette in [DARK, LIGHT] {
            assert!(contrast(palette.letter, palette.plate) >= 7.0);
            assert!(contrast(palette.typed, palette.plate) >= 4.5);
            assert!(contrast(palette.on_accent, palette.accent) >= 4.5);
        }
    }

    #[test]
    fn every_icon_shows_on_a_contrast_theme_of_its_own_colour() {
        let theme = Palette {
            line: Color(0xFFFFFF),
            plate: Color(0),
            line_width: 2,
            ..DARK
        };
        for mark in [Mark::On, Mark::Paused, Mark::Problem] {
            let mut pixels = vec![0u32; 16 * 16];
            let mut canvas = Canvas {
                width: 16,
                height: 16,
                pixels: &mut pixels,
            };
            icon(&mut canvas, 16, mark, &theme);
            let seen = pixels.iter().filter(|&&p| p & 0xFF_FFFF != 0).count();
            assert!(seen > 40, "only {seen} pixels show");
        }
    }

    #[test]
    fn a_label_stays_inside_its_place_at_any_scale() {
        for scale in [80, 100, 125, 150, 175, 200, 300] {
            let settings = crate::session::Settings {
                alphabet: String::new(),
                label_height: LABEL_HEIGHT,
                label_padding: LABEL_PADDING,
                letter_width: LETTER_WIDTH,
            };
            let (w, h) = settings.label_size(2, scale);
            let (width, height) = (w + 8, h + 8);
            let mut pixels = vec![0; (width * height) as usize];
            let mut canvas = Canvas {
                width,
                height,
                pixels: &mut pixels,
            };
            let place = Rect::sized(4, 4, w, h);
            label(&mut canvas, place, "wm", 1, scale, &DARK);
            for (i, pixel) in pixels.iter().enumerate() {
                let point = crate::geometry::Point {
                    x: i as i32 % width,
                    y: i as i32 / width,
                };
                assert!(*pixel == 0 || place.contains(point), "{scale} % {point:?}");
            }
        }
    }
}
