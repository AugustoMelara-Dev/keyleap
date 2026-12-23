//! Draws the pictures the page needs as files, with the painter of the app.
//! `site/build` runs it and turns the raw pixels into PNG.
//!
//!     art <folder>
//!
//! Each file is named `<name>-<width>x<height>.rgba`.

use std::path::Path;

use keyleap_core::geometry::Rect;
use keyleap_core::paint::{DARK, LIGHT, label};
use keyleap_core::raster::{Color, Font};
use keyleap_page::Picture;

const BACKGROUND: Color = Color(0xFCFCFD);
const INK: Color = Color(0x16171A);
const SECOND: Color = Color(0x5E626B);
const BORDER: Color = Color(0x8A8E97);

/// What shows when someone shares the link: the sentence, and three buttons
/// with their labels.
fn card(first: &str, second: &str, buttons: [&str; 3]) -> Picture {
    let (width, height) = (1200, 630);
    Picture::new(Rect::sized(0, 0, width, height), |canvas| {
        canvas.fill_rect(Rect::sized(0, 0, width, height), BACKGROUND);
        let longest = Font::Title.width(first, 1.0).max(Font::Title.width(second, 1.0));
        let size = (1040.0 / longest).min(96.0);
        canvas.text(Font::Title, size, (80.0, 190.0), first, INK);
        canvas.text(Font::Title, size, (80.0, 190.0 + size * 1.12), second, SECOND);
        let mut left = 80;
        for (text, letter) in buttons.into_iter().zip(["s", "a", "d"]) {
            let wide = Font::Text.width(text, 34.0) as i32 + 104;
            let button = Rect::sized(left, 432, wide, 88);
            canvas.fill_rect(button, BORDER);
            let inside = Rect::new(
                button.left + 2,
                button.top + 2,
                button.right - 2,
                button.bottom - 2,
            );
            canvas.fill_rect(inside, Color(0xFFFFFF));
            let at = ((button.left + 64) as f32, (button.top + 56) as f32);
            canvas.text(Font::Text, 34.0, at, text, INK);
            let tag = Rect::sized(button.left - 16, button.top - 18, 56, 66);
            label(canvas, tag, letter, 0, 330, &DARK);
            left += wide + 40;
        }
    })
}

fn main() -> std::io::Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let save = |name: &str, picture: Picture| {
        let file = format!("{name}-{}x{}.rgba", picture.width, picture.height);
        std::fs::write(Path::new(&folder).join(file), &*picture.bytes())
    };
    for (name, palette) in [("light", DARK), ("dark", LIGHT)] {
        save(&format!("icon-32-{name}"), Picture::icon(32, &palette))?;
        save(&format!("icon-64-{name}"), Picture::icon(64, &palette))?;
    }
    save("icon-180", Picture::icon(180, &DARK))?;
    save(
        "card-en",
        card(
            "Every button gets a letter.",
            "Type it and it’s clicked.",
            ["New note", "Pin", "Delete"],
        ),
    )?;
    save(
        "card-es",
        card(
            "Cada botón tiene su letra.",
            "La escribís y hacés clic.",
            ["Nota nueva", "Fijar", "Borrar"],
        ),
    )
}
