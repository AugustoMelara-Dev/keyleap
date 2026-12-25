//! What the icon of the app and its menu look like, used with labels.

use keyleap_core::geometry::Rect;
use keyleap_core::name::APP_NAME;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use super::{Set, slowly};
use crate::checks::{DOT, idle};
use crate::hands::*;
use crate::spy::Seen;

const ANYWHERE: Rect = Rect::new(0, 0, i32::MAX, i32::MAX);

/// Everywhere, so also the taskbar, and a right click on our own icon. Leaves
/// its menu open, with labels.
pub(super) fn tray_menu(set: &Set, names: [&str; 2]) -> Result<Seen, String> {
    let everything = [VK_LMENU, VK_LSHIFT, DOT];
    let find = |seen: &Seen| {
        let mut all = seen.labels.iter().zip(&seen.names);
        let ours = all.find(|(_, name)| name.as_str().starts_with(APP_NAME));
        ours.map(|((label, _), _)| label.clone())
    };
    let mut seen = set.ask(&everything)?;
    if find(&seen).is_none() {
        // Windows keeps new icons behind an arrow.
        slowly(
            &set.named(&seen, ANYWHERE, "Show Hidden Icons")
                .or_else(|_| set.named(&seen, ANYWHERE, "Show hidden icons"))?,
        );
        idle(set.eyes)?;
        pause(900);
        seen = set.ask(&everything)?;
    }
    let label = find(&seen).ok_or("no label on our icon")?;
    set.photo(names[0]);
    let (first, last) = label.split_at(label.len() - 1);
    slowly(first);
    down(VK_LSHIFT);
    slowly(last);
    up(VK_LSHIFT);
    pause(300);
    let seen = set.read().map_err(|_| "no labels on the menu")?;
    set.photo(names[1]);
    Ok(seen)
}

pub(super) fn tray(set: &Set) -> Result<String, String> {
    let _camera = set.film("tray")?;
    let seen = tray_menu(set, ["tray", "tray-menu"])?;
    slowly(&set.named(&seen, ANYWHERE, "Pause")?);
    idle(set.eyes)?;
    pause(900);
    alt(DOT);
    let paused = set.eyes.wait(1500, |s| s.showing).is_none();
    // The icon is behind the arrow, and there are no labels to open it.
    chord(&[VK_LWIN, VK_B]);
    pause(400);
    tap(VK_RETURN);
    pause(900);
    set.photo("tray-paused");
    tap(VK_ESCAPE);
    if !paused {
        return Err("it did not pause".into());
    }
    Ok("paused from its icon".into())
}
