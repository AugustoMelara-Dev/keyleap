//! What each page has and how it looks: the list of its controls, what lies
//! behind them and how each one is drawn.

mod labels;
mod programs;
mod shortcuts;
mod system;
mod welcome;

use tagleap_core::geometry::Rect;
use tagleap_core::name::APP_NAME;
use tagleap_core::paint::{DARK, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, Mark, Palette, icon, label};
use tagleap_core::raster::{Canvas, Font};

use crate::colors::Colors;
use crate::copy::{self, Pair, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, SECTIONS, Section, Touch};

/// Of the window, at 100 %.
pub const SIZE: (i32, i32) = (900, 480);
/// Where every control of a page starts and where the page ends.
const LEFT: i32 = 216;
const RIGHT: i32 = 868;
const NAV_RIGHT: i32 = 184;

pub fn controls(state: &State) -> Vec<Control> {
    if state.welcome.is_some() {
        return welcome::controls(state);
    }
    let tongue = state.tongue();
    let places = SECTIONS.iter().enumerate().map(|(i, &section)| {
        let place = Rect::sized(16, 84 + i as i32 * 44, NAV_RIGHT - 32, 36);
        let name = say(tongue, copy::section(section)).to_owned();
        (Id::Section(section), place, name)
    });
    let mut all: Vec<Control> = Control::radios(places.collect(), Some(state.section as usize)).collect();
    let (first, second) = sentence(state);
    let mut name = format!("{} {}", say(tongue, first), say(tongue, second));
    if state.section == Section::Windows {
        name = format!("{name} {}", system::spoken(state));
    }
    all.push(Control::text(Id::Heading, Rect::new(LEFT, 24, RIGHT, 56), name));
    all.extend(match state.section {
        Section::Shortcuts => shortcuts::controls(state),
        Section::Labels => labels::controls(state),
        Section::Programs => programs::controls(state),
        Section::Windows => system::controls(state),
    });
    all
}

pub fn draw(state: &State, colors: &Colors, scale: i32, canvas: &mut Canvas<'_>) {
    let all = Rect::new(0, 0, canvas.width, canvas.height);
    canvas.fill_rect(all, colors.background);
    let mut pen = Pen {
        canvas,
        origin: (0, 0),
        scale,
        colors,
    };
    if state.welcome.is_some() {
        return welcome::draw(state, &mut pen);
    }
    brand(state, &mut pen);
    match state.section {
        Section::Shortcuts => shortcuts::draw(state, &mut pen),
        Section::Labels => labels::draw(state, &mut pen),
        Section::Programs => programs::draw(state, &mut pen),
        Section::Windows => system::draw(state, &mut pen),
    }
}

/// `canvas` is the control alone, ring included.
pub fn draw_control(
    state: &State,
    colors: &Colors,
    scale: i32,
    control: &Control,
    touch: Touch,
    canvas: &mut Canvas<'_>,
) {
    let all = Rect::new(0, 0, canvas.width, canvas.height);
    canvas.fill_rect(all, colors.background);
    let pixels = control.pixels(scale);
    let mut pen = Pen {
        canvas,
        origin: (pixels.left, pixels.top),
        scale,
        colors,
    };
    let pen = &mut pen;
    if state.welcome.is_some() {
        // The next key goes to the labels, not to what has the focus.
        let focus = touch.focus && !state.showing;
        return welcome::draw_control(state, pen, control, Touch { focus, ..touch });
    }
    match control.id {
        Id::Heading => heading(state, pen, control.place),
        Id::Section(_) => nav(pen, control, touch),
        Id::Shortcut(_) | Id::Switch(_) => shortcuts::draw_control(state, pen, control, touch),
        Id::Letter(_) | Id::Size(_) | Id::Theme(_) => labels::draw_control(state, pen, control, touch),
        Id::Program(_) | Id::MorePrograms => programs::draw_control(state, pen, control, touch),
        _ => system::draw_control(state, pen, control, touch),
    }
}

fn brand(state: &State, pen: &mut Pen<'_, '_>) {
    let mark = pen.place(Rect::sized(28, 26, 28, 28));
    let size = mark.width();
    let mut pixels = vec![0; (size * size) as usize];
    let mut small = Canvas {
        width: size,
        height: size,
        pixels: &mut pixels,
    };
    let palette = state.system.contrast.unwrap_or(if state.system.dark {
        tagleap_core::paint::LIGHT
    } else {
        DARK
    });
    icon(&mut small, size, Mark::On, &palette);
    for (i, &pixel) in pixels.iter().enumerate() {
        let (x, y) = (mark.left + i as i32 % size, mark.top + i as i32 / size);
        let below = &mut pen.canvas.pixels[(y * pen.canvas.width + x) as usize];
        *below = over(pixel, *below);
    }
    let style = pen.style(Font::Title, 18, pen.colors.ink);
    pen.left(style, Rect::new(66, 26, NAV_RIGHT, 54), APP_NAME);
    let divider = pen.colors.divider;
    let line = Rect::sized(NAV_RIGHT, 0, 0, SIZE.1);
    pen.rule(line, divider);
}

/// A premultiplied pixel over a solid one.
fn over(pixel: u32, below: u32) -> u32 {
    let clear = 255 - (pixel >> 24);
    let channel = |shift: u32| {
        let sum = (pixel >> shift & 255) + (below >> shift & 255) * clear / 255;
        sum.min(255) << shift
    };
    0xFF00_0000 | channel(16) | channel(8) | channel(0)
}

fn sentence(state: &State) -> (Pair, Pair) {
    let (first, second) = copy::heading(state.section);
    (first, if state.unsaved { copy::UNSAVED } else { second })
}

/// The sentence at the top: what it is, and what to do in a quieter tone.
fn heading(state: &State, pen: &mut Pen<'_, '_>, place: Rect) {
    let tongue = state.tongue();
    let (first, second) = sentence(state);
    let ink = pen.style(Font::Title, 22, pen.colors.ink);
    let quiet = pen.style(quieter(pen), 22, pen.colors.second);
    let end = pen.left(ink, place, say(tongue, first));
    pen.left(
        quiet,
        Rect {
            left: end + 7,
            ..place
        },
        say(tongue, second),
    );
}

/// Where every text has the same colour, the second sentence is lighter in weight.
fn quieter(pen: &Pen<'_, '_>) -> Font {
    if pen.colors.second == pen.colors.ink {
        Font::Body
    } else {
        Font::Title
    }
}

fn nav(pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    let place = control.place;
    let c = *pen.colors;
    pen.ring(place, touch);
    // A fill, because a line around it is what the focus looks like.
    let solid = c.second == c.ink;
    if control.checked {
        pen.solid(place, if solid { c.ink } else { c.pressed });
    } else if touch.hover {
        pen.outlined(place, c.field, c.border, 1);
    }
    let color = match control.checked {
        true if solid => c.background,
        false if !touch.hover => c.second,
        _ => c.ink,
    };
    let style = pen.style(Font::Text, 16, color);
    let words = Rect {
        left: place.left + 12,
        ..place
    };
    let name = control.name.replace('&', "");
    let baseline = pen.middle(words, style.size);
    pen.text(style, (words.left, baseline), words.right, &name);
    if touch.mnemonics {
        let before = control.name.find('&').unwrap_or(0);
        let letter = &name[before..][..1];
        let x = words.left + style.width(&name[..before]);
        pen.rule(Rect::sized(x, baseline + 3, style.width(letter), 1), color);
    }
}

/// The name of a group of controls, above them.
fn group(state: &State, pen: &mut Pen<'_, '_>, top: i32, right: i32, name: Pair, aside: &str) {
    let place = Rect::new(LEFT, top, right, top + 20);
    let style = pen.plain();
    let end = pen.left(style, place, say(state.tongue(), name));
    let quiet = pen.quiet();
    pen.left(
        quiet,
        Rect {
            left: end + 10,
            ..place
        },
        aside,
    );
}

/// How big the label of two letters is, at `size` percent.
fn label_size(size: i32) -> (i32, i32) {
    let px = |value: i32| (value * size + 50) / 100;
    (px(LABEL_PADDING) * 2 + px(LETTER_WIDTH) * 2, px(LABEL_HEIGHT))
}

/// A real label with its corner at `at`.
fn real_label(pen: &mut Pen<'_, '_>, at: (i32, i32), text: &str, typed: usize, size: i32, palette: &Palette) {
    let scale = size * pen.scale / 100;
    let (width, height) = label_size(scale);
    let corner = pen.place(Rect::sized(at.0, at.1, 0, 0));
    let place = Rect::sized(corner.left, corner.top, width, height);
    label(pen.canvas, place, text, typed, scale, palette);
}
