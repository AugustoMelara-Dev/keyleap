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
const CASES: [(&str, &str); 11] = [
    ("Buy now", "Buy now"),
    ("Letter", "Letter"),
    ("Song", "Song"),
    ("Delete", "Delete Ana"),
    ("Archive", "Archive Ana"),
    ("Undo", "Undo Ana"),
    ("Share", "Share Ana"),
    ("Cancel", "Cancel Ana"),
    ("Book", "Book Mon 3"),
    ("report.docx", "report first"),
    ("Remove", "Remove Cid"),
];

/// These stay what they are: one has a button in its middle, and the other is
/// next to a clock.
const STEADY: [(&str, &str); 2] = [("Team", "Team"), ("Blue lamp", "Blue lamp")];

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

fn label_on(asking: Asking, name: &str) -> Result<String, String> {
    asking.labels()?;
    let named = |seen: &Seen| label_named(seen, name, asking.area).is_some();
    let seen = asking.eyes.wait(1500, named);
    let label = seen.and_then(|seen| label_named(&seen, name, asking.area));
    if label.is_none() {
        asking.close_all()?;
    }
    label.ok_or("no label on it".into())
}

fn as_it_was(asking: Asking, app: &Opened, name: &str, says: &str) -> Result<String, String> {
    face(app.window);
    let label = label_on(asking, name)?;
    let landing = land(app, says, &label);
    let said = message();
    asking.close_all()?;
    match landing {
        Landing::Right => Ok("reached".into()),
        Landing::Nowhere => Err(format!("nothing happened: {said:?}")),
        Landing::Wrong(other) => Err(format!("it reached {other:?}")),
    }
}

fn after_it_changed(asking: Asking, app: &Opened, name: &str, says: &str) -> Result<String, String> {
    face(app.window);
    let label = label_on(asking, name)?;
    change(app);
    let landing = land(app, says, &label);
    let said = message();
    asking.close_all()?;
    // Back to how it was, for the next one.
    change(app);
    match landing {
        Landing::Nowhere if !said.is_empty() => Ok(format!("nothing was clicked: {said:?}")),
        Landing::Nowhere => Err("nothing happened, without a word".into()),
        Landing::Right => Err("it was clicked, and it is not there any more".into()),
        Landing::Wrong(other) => Err(format!("it reached {other:?}")),
    }
}

pub fn run(asking: Asking, app: &Opened, report: &mut Report) {
    for (name, says) in CASES {
        let same = as_it_was(asking, app, name, says);
        report.check(&format!("{name:?} as it was"), same);
        let changed = after_it_changed(asking, app, name, says);
        report.check(&format!("{name:?} after it changed"), changed);
    }
    for (name, says) in STEADY {
        let clicked = as_it_was(asking, app, name, says);
        report.check(&format!("{name:?}, only itself"), clicked);
    }
}
