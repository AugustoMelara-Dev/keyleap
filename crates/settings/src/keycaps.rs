//! A shortcut as the keys of a keyboard, one box each.

use keyleap_core::config::Shortcut;
use keyleap_core::geometry::Rect;
use keyleap_core::raster::Font;
use keyleap_core::words::{self, Tongue};

use crate::copy::say;
use crate::pen::Pen;

/// What Windows says is written on a key.
pub type Signs = fn(u32) -> Option<char>;

/// What is written on each key, modifiers first.
pub fn names(shortcut: Shortcut, tongue: Tongue, signs: Signs) -> Vec<String> {
    // The letters we have a drawing for.
    words::key_names(shortcut, tongue, |key| {
        signs(key).filter(|&sign| sign.is_ascii_graphic() || sign == 'Ñ')
    })
}

/// In a sentence.
pub fn sentence(shortcut: Shortcut, tongue: Tongue, signs: Signs) -> String {
    names(shortcut, tongue, signs).join(" + ")
}

/// For screen readers, which may say nothing at all for a lone dot.
pub fn spoken(shortcut: Shortcut, tongue: Tongue, signs: Signs) -> String {
    let mut keys = words::key_names(shortcut, tongue, signs);
    if let Some(last) = keys.last_mut() {
        let word = match last.as_str() {
            "." => ("period", "punto"),
            "," => ("comma", "coma"),
            "-" => ("minus", "guion"),
            "+" => ("plus", "más"),
            _ => ("", ""),
        };
        if !word.0.is_empty() {
            *last = say(tongue, word).to_owned();
        }
    }
    keys.join(" + ")
}

/// The keys in a row `height` tall: the size of what they say and their width.
fn measure(name: &str, height: i32) -> (i32, i32) {
    let size = height * 2 / 5;
    // A dot or a comma needs help to be seen.
    let sign = matches!(name, "." | ",");
    let size = if sign { size * 2 } else { size };
    let text = Font::Text.width(name, size as f32).ceil() as i32;
    (size, (text + height * 2 / 3).max(height))
}

/// How much of `room` the keys take.
pub fn width(names: &[String], height: i32, room: i32) -> i32 {
    let gap = height / 7;
    let total: i32 = names.iter().map(|name| measure(name, height).1 + gap).sum();
    (total - gap).min(room)
}

/// Draws the keys from the left. When they do not fit, one long key says it all.
pub fn draw(pen: &mut Pen<'_, '_>, place: Rect, names: &[String], hover: bool, pressed: bool) {
    let height = place.height();
    let ink = pen.colors.ink;
    let line = if hover { ink } else { pen.colors.border };
    let fill = if pressed {
        pen.colors.pressed
    } else {
        pen.colors.field
    };
    if width(names, height, i32::MAX) > place.width() {
        pen.outlined(place, fill, line, 1);
        let small = pen.style(Font::Text, 14, ink);
        return pen.centered(small, place, &names.join("+"));
    }
    let mut x = place.left;
    for name in names {
        let (size, width) = measure(name, height);
        let key = Rect::sized(x, place.top, width, height);
        pen.outlined(key, fill, line, 1);
        let style = pen.style(Font::Text, size, ink);
        // Signs stay on the line of the letters.
        let baseline = pen.middle(key, height * 2 / 5);
        let left = x + (width - style.width(name)) / 2;
        pen.text(style, (left, baseline), key.right, name);
        x = key.right + height / 7;
    }
}
