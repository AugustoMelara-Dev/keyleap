//! The film at the top of the README: a new folder, named and opened, without
//! touching the mouse.

use keyleap_core::geometry::Rect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::{Set, slowly};
use crate::apps;
use crate::checks::{DOT, idle};
use crate::hands::*;

const FOLDER: &str = r"C:\Trips";
/// Small, so that its letters can be read in a small picture.
const WINDOW: Rect = Rect::sized(200, 160, 1120, 620);

pub(super) fn demo(set: &Set) -> Result<String, String> {
    let _ = std::fs::remove_dir_all(FOLDER);
    for name in ["Copenhagen", "Kyoto", "Tegucigalpa"] {
        std::fs::create_dir_all(format!(r"{FOLDER}\{name}")).map_err(|e| e.to_string())?;
    }
    let app = apps::explorer_at(FOLDER).open()?;
    let (left, top, wide, high) = (WINDOW.left, WINDOW.top, WINDOW.width(), WINDOW.height());
    // SAFETY: plain values.
    let _ = unsafe { SetWindowPos(app.window, None, left, top, wide, high, SWP_NOZORDER) };
    // SAFETY: plain values. Out of the picture, where it belongs.
    let _ = unsafe { SetCursorPos(1800, 900) };
    pause(1500);
    let _camera = set.film("demo")?;
    let seen = set.ask(&[VK_LMENU, DOT])?;
    slowly(&set.named(&seen, app.frame(), "New")?);
    // Its menu gets letters by itself.
    let entries = [
        "Folder",
        "Shortcut",
        "Text Document",
        "Compressed (zipped) Folder",
    ];
    let menu = |seen: &crate::spy::Seen| entries.iter().all(|name| set.named(seen, WINDOW, name).is_ok());
    set.eyes
        .wait(4000, menu)
        .ok_or("part of the menu has no letters")?;
    pause(900);
    slowly(&set.named(&set.eyes.now(), WINDOW, "Folder")?);
    idle(set.eyes)?;
    let made = || {
        let all = std::fs::read_dir(FOLDER).ok()?.flatten();
        all.map(|e| e.file_name())
            .find(|name| name.to_string_lossy().starts_with("New"))
    };
    wait(4000, made).ok_or("no new folder")?;
    pause(700);
    down(VK_LSHIFT);
    slowly("l");
    up(VK_LSHIFT);
    slowly("isbon");
    tap(VK_RETURN);
    let lisbon = std::path::Path::new(FOLDER).join("Lisbon");
    wait(2000, || lisbon.exists().then_some(())).ok_or("the name did not get there")?;
    pause(700);
    let seen = set.ask(&[VK_LMENU, DOT])?;
    let label = set.named(&seen, app.frame(), "Lisbon")?;
    let (first, last) = label.split_at(label.len() - 1);
    slowly(first);
    // With Alt it is a double click.
    down(VK_LMENU);
    slowly(last);
    up(VK_LMENU);
    let opened = || {
        title_of(app.window)
            .to_lowercase()
            .starts_with("lisbon")
            .then_some(())
    };
    wait(4000, opened).ok_or("it did not open")?;
    pause(900);
    Ok("made, named and opened a folder".into())
}
