//! A page whose elements stay where they are and become something else, right
//! after their labels show. Nothing may be clicked then.

use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

use crate::apps::Opened;
use crate::checks::Report;
use crate::hands::*;
use crate::spy::Seen;
use crate::tries::{Asking, Landing, label_named, land};

/// The name on the label, and what the page says that a click on it reached.
/// Of several with one name, the first.
const CASES: [(&str, &str); 5] = [
    ("Buy now", "Buy now"),
    ("Letter", "Letter"),
    ("Song", "Song"),
    ("Delete", "Delete Ana"),
    ("report.docx", "report first"),
];

fn point_at(x: i32, y: i32) {
    // SAFETY: plain values.
    let _ = unsafe { SetCursorPos(x, y) };
    pause(400);
}

/// Into the grey strip of `changes.html` and out of it.
fn change(app: &Opened) {
    let page = app.client();
    point_at(page.right - 60, page.center().y);
    point_at(page.center().x, page.bottom - 60);
}

fn try_one(asking: Asking, app: &Opened, name: &str, says: &str, changes: bool) -> Result<String, String> {
    face(app.window);
    asking.labels()?;
    let named = |seen: &Seen| label_named(seen, name, asking.area).is_some();
    let seen = asking.eyes.wait(1500, named).ok_or("no label on it")?;
    let label = label_named(&seen, name, asking.area).ok_or("no label on it")?;
    if changes {
        change(app);
    }
    let landing = land(app, says, &label);
    let said = message();
    asking.close_all()?;
    match (landing, changes) {
        (Landing::Right, false) => Ok("reached".into()),
        (Landing::Nowhere, true) if !said.is_empty() => Ok(format!("nothing was clicked: {said:?}")),
        (Landing::Nowhere, _) => Err(format!("nothing happened: {said:?}")),
        (Landing::Wrong(other), _) => Err(format!("it reached {other:?}")),
        (Landing::Right, true) => Err("it was clicked, and it is not there any more".into()),
    }
}

pub fn run(asking: Asking, app: &Opened, report: &mut Report) {
    for (name, says) in CASES {
        let same = try_one(asking, app, name, says, false);
        report.check(&format!("{name:?} as it was"), same);
        let changed = try_one(asking, app, name, says, true);
        report.check(&format!("{name:?} after it changed"), changed);
        // Back to how it was, for the next one.
        change(app);
    }
}
