//! Which letters, how big and in which colours, next to labels that show it.

use tagleap_core::config::Theme;
use tagleap_core::geometry::Rect;
use tagleap_core::labels::Labeler;
use tagleap_core::paint::Palette;
use tagleap_core::raster::{Canvas, Color, Font};

use super::{LEFT, RIGHT, group, label_size, over, real_label};
use crate::copy::{self, SAMPLES, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, SIZE_CHOICES, THEMES, Touch};

/// Ten keys of 32 with room for their rings.
const PITCH: i32 = 40;
const END: i32 = LEFT + PITCH * 10 - 8;
const LETTERS: i32 = 84;
const SIZES: i32 = 256;
const LOOKS: i32 = 364;
const PREVIEW: i32 = END + 24;

/// The size and the theme share the width of the keyboard.
fn cell(index: usize, count: i32, top: i32, height: i32) -> Rect {
    // Whole pixels, and the last one ends where the keyboard does.
    let edge = |i: i32| LEFT + (END - LEFT + 8) * i / count;
    let index = index as i32;
    Rect::new(edge(index), top, edge(index + 1) - 8, top + height)
}

pub fn controls(state: &State) -> Vec<Control> {
    let tongue = state.tongue();
    let mut all = Vec::new();
    for (row, letters) in state.system.keyboard.iter().enumerate() {
        for (column, letter) in letters.chars().enumerate() {
            let place = Rect::sized(
                LEFT + column as i32 * PITCH,
                LETTERS + 28 + row as i32 * PITCH,
                32,
                32,
            );
            let used = state.config.alphabet.contains(letter);
            let name = letter.to_ascii_uppercase();
            let index = all.len();
            all.push(Control::check(Id::Letter(letter), place, name, used).in_group(index));
        }
    }
    let name = say(tongue, copy::SIZE);
    let sizes = SIZE_CHOICES.iter().enumerate().map(|(i, size)| {
        let place = cell(i, SIZE_CHOICES.len() as i32, SIZES + 28, 52);
        (Id::Size(i), place, format!("{name}: {size} %"))
    });
    let chosen = SIZE_CHOICES.iter().position(|size| *size == state.config.size);
    all.extend(Control::radios(sizes.collect(), chosen));
    if state.system.contrast.is_some() {
        // Nothing to choose: the theme of Windows has already chosen.
        return all;
    }
    let name = say(tongue, copy::THEME);
    let themes = THEMES.iter().enumerate().map(|(i, theme)| {
        let place = cell(i, THEMES.len() as i32, LOOKS + 28, 44);
        let theme = say(tongue, copy::theme(*theme));
        (Id::Theme(i), place, format!("{name}: {theme}"))
    });
    let chosen = THEMES.iter().position(|theme| *theme == state.config.theme);
    all.extend(Control::radios(themes.collect(), chosen));
    all
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    let tongue = state.tongue();
    let letters = if state.too_few {
        say(tongue, copy::THREE_AT_LEAST).to_owned()
    } else {
        copy::letters_in_use(tongue, state.config.alphabet.len())
    };
    group(state, pen, LETTERS, END, copy::LETTERS, &letters);
    let size = format!("{} %", state.config.size);
    group(state, pen, SIZES, END, copy::SIZE, &size);
    group(state, pen, LOOKS, END, copy::THEME, "");
    let help = match (state.system.contrast, state.config.theme) {
        (Some(_), _) => Some(copy::CONTRAST_THEME),
        (None, Theme::Auto) => Some(copy::AUTO_THEME),
        _ => None,
    };
    if let Some(help) = help {
        let quiet = pen.quiet();
        let top = if state.system.contrast.is_some() {
            LOOKS + 24
        } else {
            LOOKS + 78
        };
        let place = Rect::new(LEFT, top, RIGHT, top + 20);
        pen.left(quiet, place, say(tongue, help));
    }
    preview(state, pen);
}

/// Three labels of the real alphabet: two that share the first letter and one
/// that goes away when it is typed.
fn examples(alphabet: &str) -> Vec<String> {
    let all = Labeler::new(alphabet).map_or_else(|_| Vec::new(), |mut l| l.take(alphabet.len().pow(2), true));
    let first = alphabet.chars().next();
    let of = |same: bool| all.iter().filter(move |l| (l.chars().next() == first) == same);
    let mut chosen: Vec<String> = of(true).take(2).chain(of(false).take(1)).cloned().collect();
    chosen.swap(1, 2);
    chosen
}

/// The right half of a label, over another one.
fn half_label(pen: &mut Pen<'_, '_>, at: (i32, i32), text: &str, palette: &Palette) {
    let (width, height) = label_size(100);
    let place = pen.place(Rect::sized(at.0, at.1, width, height));
    let (width, height) = (place.width() + 2, place.height() + 2);
    let mut pixels = vec![0; (width * height) as usize];
    let mut canvas = Canvas {
        width,
        height,
        pixels: &mut pixels,
    };
    let mut small = Pen {
        canvas: &mut canvas,
        origin: (0, 0),
        scale: pen.scale,
        colors: pen.colors,
    };
    real_label(&mut small, (0, 0), text, 0, 100, palette);
    for (i, &pixel) in pixels.iter().enumerate() {
        let (x, y) = (i as i32 % width, i as i32 / width);
        if x >= place.width() / 2 && pixel != 0 {
            let at = (place.top + y) * pen.canvas.width + place.left + x;
            let below = &mut pen.canvas.pixels[at as usize];
            *below = over(pixel, *below);
        }
    }
}

fn preview(state: &State, pen: &mut Pen<'_, '_>) {
    let tongue = state.tongue();
    let palette = state.labels(state.config.theme);
    let (width, height) = label_size(state.config.size);
    let column = (RIGHT - PREVIEW) / 2;
    let quiet = pen.quiet();
    let labels = examples(&state.config.alphabet);
    let after = copy::after_typing(tongue, &labels[0][..1].to_uppercase());
    for (i, caption) in [say(tongue, copy::AT_FIRST), &after].into_iter().enumerate() {
        let left = PREVIEW + 12 + i as i32 * column;
        let place = Rect::new(left, LETTERS, RIGHT, LETTERS + 20);
        pen.left(quiet, place, caption);
    }
    let line = pen.colors.divider;
    let backgrounds = [
        (Color(0xFFFFFF), Color(0x16171A)),
        (Color(0x131416), Color(0xF3F4F6)),
    ];
    for (row, (paper, ink)) in backgrounds.into_iter().enumerate() {
        let top = LETTERS + 28 + row as i32 * 166;
        let panel = Rect::sized(PREVIEW, top, RIGHT - PREVIEW, 158);
        pen.outlined(panel, paper, line, 1);
        for (i, (text, word)) in labels.iter().zip(SAMPLES).enumerate() {
            let middle = top + 29 + i as i32 * 50;
            for typed in [0, 1] {
                let left = PREVIEW + 12 + typed as i32 * column;
                let style = pen.style(Font::Text, 14, ink);
                let words = Rect::new(left + width + 6, middle - 10, left + column, middle + 10);
                pen.left(style, words, say(tongue, word));
                if typed == 0 || text.starts_with(&labels[0][..1]) {
                    let at = (left, middle - height / 2);
                    real_label(pen, at, text, typed, state.config.size, &palette);
                }
            }
        }
    }
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    let place = control.place;
    let c = *pen.colors;
    pen.choice(place, control.checked, touch);
    let letters: String = state.config.alphabet.chars().take(2).collect();
    match control.id {
        Id::Letter(_) => {
            // Full, like every other thing that is on.
            if control.checked {
                pen.solid(place, if touch.pressed { c.second } else { c.ink });
            }
            let color = if control.checked { c.background } else { c.second };
            let font = if control.checked { Font::Title } else { Font::Body };
            let style = pen.style(font, 16, color);
            pen.centered(style, place, &control.name);
        }
        Id::Size(i) => {
            let (width, height) = label_size(SIZE_CHOICES[i]);
            let center = place.center();
            let at = (center.x - width / 2, center.y - height / 2);
            let palette = state.labels(state.config.theme);
            real_label(pen, at, &letters, 0, SIZE_CHOICES[i], &palette);
        }
        Id::Theme(i) => {
            let palette = state.labels(THEMES[i]);
            let name = say(state.tongue(), copy::theme(THEMES[i]));
            let style = pen.plain();
            let (width, height) = label_size(100);
            let left = place.left + (place.width() - width - 8 - style.width(name)) / 2;
            let at = (left, place.center().y - height / 2);
            real_label(pen, at, &letters, 0, 100, &palette);
            if THEMES[i] == Theme::Auto {
                // Either of the two: half of each.
                let other = state.labels(state.other_theme());
                half_label(pen, at, &letters, &other);
            }
            let words = Rect {
                left: left + width + 8,
                ..place
            };
            pen.left(style, words, name);
        }
        _ => {}
    }
}
