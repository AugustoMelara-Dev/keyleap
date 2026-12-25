//! Draws in the coordinates of the page at 100 %, wherever the canvas starts
//! and whatever the scale is.

use tagleap_core::geometry::Rect;
use tagleap_core::raster::{Canvas, Color, Font, Icon, plate};

use crate::colors::Colors;
use crate::view::Touch;

/// Nothing here is smaller than this.
const SMALLEST: i32 = 14;
const CORNER: f32 = 4.0;
/// The capitals are this tall, in parts of the size.
const CAPITAL: f32 = 0.668;

pub struct Pen<'a, 'b> {
    pub canvas: &'a mut Canvas<'b>,
    /// The pixel of the window where the canvas starts.
    pub origin: (i32, i32),
    pub scale: i32,
    pub colors: &'a Colors,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub font: Font,
    pub size: i32,
    pub color: Color,
}

impl Style {
    pub fn width(&self, text: &str) -> i32 {
        self.font.width(text, self.size as f32).ceil() as i32
    }
}

impl Pen<'_, '_> {
    /// What people read.
    pub fn plain(&self) -> Style {
        self.style(Font::Text, 16, self.colors.ink)
    }

    /// What explains it.
    pub fn quiet(&self) -> Style {
        self.style(Font::Body, 14, self.colors.second)
    }

    pub fn style(&self, font: Font, size: i32, color: Color) -> Style {
        Style { font, size, color }
    }

    fn px(&self, value: i32) -> i32 {
        (value * self.scale + 50).div_euclid(100)
    }

    /// To pixels of the canvas.
    pub fn place(&self, r: Rect) -> Rect {
        let (x, y) = self.origin;
        Rect::new(
            self.px(r.left) - x,
            self.px(r.top) - y,
            self.px(r.right) - x,
            self.px(r.bottom) - y,
        )
    }

    /// A line of text that must end before `right`. Too long is a mistake in
    /// the design, so tests stop there. Returns where it ends.
    pub fn text(&mut self, style: Style, (x, baseline): (i32, i32), right: i32, text: &str) -> i32 {
        debug_assert!(style.size >= SMALLEST, "{text:?} is too small");
        let end = x + style.width(text);
        debug_assert!(end <= right, "{text:?} is {} too wide", end - right);
        let start = self.place(Rect::sized(x, baseline, 0, 0));
        let size = style.size as f32 * self.scale as f32 / 100.0;
        let at = (start.left as f32, start.top as f32);
        self.canvas.text(style.font, size, at, text, style.color);
        end
    }

    /// Where the baseline goes so that capitals sit in the middle.
    pub fn middle(&self, place: Rect, size: i32) -> i32 {
        place.top + ((place.height() as f32 + size as f32 * CAPITAL) / 2.0).round() as i32
    }

    pub fn centered(&mut self, style: Style, place: Rect, text: &str) {
        let x = place.left + (place.width() - style.width(text)) / 2;
        let baseline = self.middle(place, style.size);
        debug_assert!(x >= place.left, "{text:?} is wider than its box");
        self.text(style, (x, baseline), place.right, text);
    }

    pub fn left(&mut self, style: Style, place: Rect, text: &str) -> i32 {
        let baseline = self.middle(place, style.size);
        self.text(style, (place.left, baseline), place.right, text)
    }

    /// A box with a line around it. `width` at 100 %.
    pub fn outlined(&mut self, place: Rect, fill: Color, line: Color, width: i32) {
        let r = self.place(place);
        let line_px = self.px(width).max(1) as f32;
        let radius = CORNER * self.scale as f32 / 100.0;
        let shape = |by: f32| {
            let (l, t) = (r.left as f32 + by, r.top as f32 + by);
            let (right, b) = (r.right as f32 - by, r.bottom as f32 - by);
            plate(l, t, right, b, 0.0, (radius - by).max(0.0))
        };
        self.canvas.fill(&[shape(0.0)], line);
        self.canvas.fill(&[shape(line_px)], fill);
    }

    pub fn icon(&mut self, place: Rect, icon: &Icon) {
        let place = self.place(place);
        self.canvas.icon(place, icon);
    }

    pub fn solid(&mut self, place: Rect, color: Color) {
        self.outlined(place, color, color, 1);
    }

    /// A line of one pixel, or more on large scales.
    pub fn rule(&mut self, place: Rect, color: Color) {
        let mut r = self.place(place);
        r.right = r.right.max(r.left + 1);
        r.bottom = r.bottom.max(r.top + 1);
        self.canvas.fill_rect(r, color);
    }

    /// Around what has the focus, with some air in between.
    pub fn ring(&mut self, place: Rect, touch: Touch) {
        if touch.focus {
            let out = |by: i32| {
                Rect::new(
                    place.left - by,
                    place.top - by,
                    place.right + by,
                    place.bottom + by,
                )
            };
            self.outlined(out(4), self.colors.background, self.colors.ink, 2);
        }
    }

    /// The box of something that can be chosen.
    pub fn choice(&mut self, place: Rect, chosen: bool, touch: Touch) {
        self.ring(place, touch);
        let c = *self.colors;
        let fill = if touch.pressed { c.pressed } else { c.field };
        let (line, width) = match (chosen, touch.hover) {
            (true, _) => (c.ink, c.selected_line),
            (false, true) => (c.ink, 1),
            (false, false) => (c.border, 1),
        };
        self.outlined(place, fill, line, width);
    }

    /// The main action of a page.
    pub fn main_button(&mut self, place: Rect, text: &str, touch: Touch) {
        self.ring(place, touch);
        let c = *self.colors;
        self.solid(place, if touch.pressed { c.second } else { c.ink });
        let style = self.style(Font::Text, 16, c.background);
        self.centered(style, place, text);
    }

    pub fn button(&mut self, place: Rect, text: &str, touch: Touch) {
        self.choice(place, false, touch);
        let style = self.plain();
        self.centered(style, place, text);
    }

    /// A word that acts. Its box shows when the mouse is on it.
    pub fn link(&mut self, place: Rect, text: &str, touch: Touch) {
        self.ring(place, touch);
        let c = *self.colors;
        if touch.hover || touch.pressed {
            let fill = if touch.pressed { c.pressed } else { c.field };
            self.outlined(place, fill, c.border, 1);
        }
        let style = self.style(Font::Text, 14, c.ink);
        self.centered(style, place, text);
    }

    /// On is full and to the right; off is empty and to the left.
    pub fn switch(&mut self, place: Rect, on: bool, touch: Touch) {
        self.ring(place, touch);
        let c = *self.colors;
        let top = place.top + (place.height() - 24) / 2;
        let track = Rect::sized(place.right - 44, top, 44, 24);
        let knob = |left: i32| Rect::sized(left, top + 5, 14, 14);
        if on {
            self.solid(track, if touch.pressed { c.second } else { c.ink });
            self.solid(knob(track.right - 19), c.background);
        } else {
            let fill = if touch.pressed { c.pressed } else { c.field };
            self.outlined(track, fill, if touch.hover { c.ink } else { c.border }, 1);
            self.solid(knob(track.left + 5), c.border);
        }
    }

    pub fn check_mark(&mut self, place: Rect, color: Color) {
        let r = self.place(place);
        let (w, h) = (r.width() as f32, r.height() as f32);
        let points = [
            (0.10, 0.52),
            (0.24, 0.38),
            (0.42, 0.56),
            (0.78, 0.18),
            (0.92, 0.32),
            (0.42, 0.84),
        ];
        let at = |(x, y): (f32, f32)| (r.left as f32 + x * w, r.top as f32 + y * h);
        self.canvas.fill(&[points.map(at).to_vec()], color);
    }

    /// The square of a check box and what it says next to it.
    pub fn check_box(&mut self, place: Rect, checked: bool, text: &str, touch: Touch) -> i32 {
        self.ring(place, touch);
        let c = *self.colors;
        let top = place.top + (place.height() - 22) / 2;
        let square = Rect::sized(place.left, top, 22, 22);
        if checked {
            self.solid(square, c.ink);
            self.check_mark(Rect::sized(square.left + 3, top + 3, 16, 16), c.background);
        } else {
            let fill = if touch.pressed { c.pressed } else { c.field };
            self.outlined(square, fill, if touch.hover { c.ink } else { c.border }, 1);
        }
        let words = Rect::new(square.right + 12, place.top, place.right, place.bottom);
        let style = self.plain();
        self.left(style, words, text)
    }

    /// Something needs the person: a sign, and then the reason.
    pub fn warning(&mut self, place: Rect, text: &str) {
        let c = *self.colors;
        let sign = Rect::sized(place.left, place.top + (place.height() - 18) / 2, 18, 18);
        self.solid(sign, c.ink);
        self.centered(self.style(Font::Title, 14, c.background), sign, "!");
        let words = Rect::new(sign.right + 8, place.top, place.right, place.bottom);
        self.left(self.style(Font::Text, 14, c.ink), words, text);
    }
}
