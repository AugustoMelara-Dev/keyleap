//! What the installer shows: the outline of a window with our labels on it. Not
//! a picture of any app: only shapes, and the same labels the app draws.

use tagleap_core::geometry::Rect;
use tagleap_core::name::initial;
use tagleap_core::paint::{DARK, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, LIGHT, Palette, label};
use tagleap_core::raster::{Canvas, Color, plate};

/// The colours of "Settings and page" in docs/design.md.
pub struct Theme {
    pub name: &'static str,
    pub background: Color,
    pub ink: Color,
    pub second: Color,
    pub divider: Color,
    pub border: Color,
    pub field: Color,
    /// The opposite of what is below, so that labels stand out.
    pub labels: &'static Palette,
}

pub const THEMES: [Theme; 3] = [
    Theme {
        name: "light",
        background: Color(0xFCFCFD),
        ink: Color(0x16171A),
        second: Color(0x5E626B),
        divider: Color(0xDEE0E4),
        border: Color(0x8A8E97),
        field: Color(0xFFFFFF),
        labels: &DARK,
    },
    Theme {
        name: "dark",
        background: Color(0x1B1C1F),
        ink: Color(0xF3F4F6),
        second: Color(0xA4A8B1),
        divider: Color(0x34363B),
        border: Color(0x7B7F88),
        field: Color(0x131416),
        labels: &LIGHT,
    },
    // A contrast theme with a black window: every line in the colour of the text.
    Theme {
        name: "contrast",
        background: Color(0x000000),
        ink: Color(0xFFFFFF),
        second: Color(0xFFFFFF),
        divider: Color(0xFFFFFF),
        border: Color(0xFFFFFF),
        field: Color(0x000000),
        labels: &LIGHT,
    },
];

/// In percent. The installer picks the one of the screen.
pub const SCALES: [i32; 7] = [100, 125, 150, 175, 200, 250, 300];

/// At 100 %.
pub const WIDTH: i32 = 272;
pub const HEIGHT: i32 = 288;

pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

impl Picture {
    fn new(width: i32, height: i32) -> Self {
        let pixels = vec![0; (width * height) as usize];
        Picture {
            width,
            height,
            pixels,
        }
    }

    fn canvas(&mut self) -> Canvas<'_> {
        Canvas {
            width: self.width,
            height: self.height,
            pixels: &mut self.pixels,
        }
    }

    pub fn png(&self) -> Vec<u8> {
        crate::png::encode(self.width as u32, self.height as u32, &self.pixels)
    }
}

/// A scale and a place to draw, in the numbers of 100 %.
struct Sketch<'a> {
    canvas: Canvas<'a>,
    scale: i32,
    theme: &'a Theme,
}

impl Sketch<'_> {
    fn px(&self, value: i32) -> i32 {
        (value * self.scale + 50) / 100
    }

    fn shape(&mut self, (x, y, w, h): (i32, i32, i32, i32), radius: i32, color: Color) {
        let [l, t, r, b] = [x, y, x + w, y + h].map(|v| self.px(v) as f32);
        let radius = (radius * self.scale) as f32 / 100.0;
        self.canvas.fill(&[plate(l, t, r, b, 0.0, radius)], color);
    }

    fn outlined(&mut self, place: (i32, i32, i32, i32), radius: i32, line: Color, inside: Color) {
        self.shape(place, radius, line);
        let [l, t, r, b] =
            [place.0, place.1, place.0 + place.2, place.1 + place.3].map(|v| self.px(v) as f32);
        let line = self.px(1) as f32;
        let radius = (radius * self.scale) as f32 / 100.0 - line;
        self.canvas.fill(
            &[plate(l + line, t + line, r - line, b - line, 0.0, radius)],
            inside,
        );
    }

    fn label(&mut self, x: i32, y: i32, text: &str) {
        let width = LETTER_WIDTH * text.len() as i32 + LABEL_PADDING * 2;
        let place = Rect::sized(self.px(x), self.px(y), self.px(width), self.px(LABEL_HEIGHT));
        label(&mut self.canvas, place, text, 0, self.scale, self.theme.labels);
    }
}

/// A search field, a list and two buttons, each with its label. All of them need
/// two keys, so nothing here is pink: the only pink one is on the real button.
pub fn window(theme: &Theme, scale: i32) -> Picture {
    let px = |value: i32| (value * scale + 50) / 100;
    let mut picture = Picture::new(px(WIDTH), px(HEIGHT));
    let mut s = Sketch {
        canvas: picture.canvas(),
        scale,
        theme,
    };
    s.outlined((0, 0, WIDTH, HEIGHT), 10, theme.divider, theme.field);
    s.outlined((24, 28, 224, 36), 6, theme.border, theme.field);
    s.shape((50, 42, 84, 8), 4, theme.divider);
    s.label(12, 20, "SD");
    for (row, (width, text)) in [(116, "AK"), (84, "JL"), (134, "DF")].into_iter().enumerate() {
        let y = 88 + 40 * row as i32;
        s.shape((24, y, 24, 24), 6, theme.divider);
        s.shape((60, y + 8, width, 8), 4, theme.divider);
        s.label(12, y - 8, text);
    }
    s.outlined((24, 224, 104, 36), 6, theme.border, theme.field);
    s.shape((56, 238, 40, 8), 4, theme.divider);
    s.label(12, 216, "SJ");
    s.shape((144, 224, 104, 36), 6, theme.ink);
    s.shape((174, 238, 44, 8), 4, theme.field);
    s.label(132, 216, "KA");
    picture
}

/// The label of the button that installs. One key away, so it is the pink one.
pub fn key(theme: &Theme, scale: i32) -> Picture {
    let px = |value: i32| (value * scale + 50) / 100;
    let mut picture = Picture::new(px(LETTER_WIDTH + LABEL_PADDING * 2), px(LABEL_HEIGHT));
    let place = Rect::sized(0, 0, picture.width, picture.height);
    label(&mut picture.canvas(), place, initial(), 0, scale, theme.labels);
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_button_that_installs_is_pink() {
        for theme in &THEMES {
            for scale in SCALES {
                let pink = |picture: Picture| picture.pixels.contains(&0xFFFF_3D85);
                assert!(!pink(window(theme, scale)));
                assert!(pink(key(theme, scale)));
            }
        }
    }
}
