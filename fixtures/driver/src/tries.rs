//! What a person does in an app, one action each: use a control by its name,
//! scroll a panel, ask for labels with a menu open.

use std::path::Path;

use keyleap_core::geometry::{Point, Rect};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::apps::{App, Opened};
use crate::checks::{DOT, idle};
use crate::expected::{After, compare, is_served};
use crate::hands::*;
use crate::outside;
use crate::spy::{Eyes, Seen};

/// How to ask for labels, and where the ones that matter are.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    pub eyes: &'a Eyes,
    /// The taskbar is never the window in front: it needs the other shortcut.
    pub everywhere: bool,
    pub area: Rect,
}

impl Asking<'_> {
    pub fn press(&self) -> std::time::Instant {
        if self.everywhere {
            chord(&[VK_LMENU, VK_LSHIFT, DOT])
        } else {
            alt(DOT)
        }
    }

    pub fn wait(&self, limit_ms: u64) -> Result<Seen, String> {
        let here = |seen: &Seen| {
            let mut places = seen.labels.iter().map(|(_, rect)| rect.center());
            places.any(|place| self.area.contains(place))
        };
        self.eyes.wait(limit_ms, here).ok_or("no labels".into())
    }

    pub fn labels(&self) -> Result<Seen, String> {
        self.press();
        self.wait(6000)
    }

    /// Labels gone, and whatever the last click opened too.
    pub fn close(&self) -> Result<(), String> {
        if self.eyes.now().showing {
            tap(VK_ESCAPE);
        }
        idle(self.eyes)
    }

    /// The same, for a click that may have opened a menu: ours show up on it
    /// a moment later and take the first Esc.
    pub fn close_all(&self) -> Result<(), String> {
        for _ in 0..3 {
            tap(VK_ESCAPE);
            pause(200);
        }
        self.close()
    }
}

/// The label of a control of ours, by its name.
pub fn label_named(seen: &Seen, name: &str, area: Rect) -> Option<String> {
    let mut all = seen.labels.iter().zip(&seen.names);
    let found = all.find(|((_, rect), called)| called.as_str() == name && area.contains(rect.center()));
    found.map(|((label, _), _)| label.clone())
}

/// The names of what got a label in `area`. Only for pages and apps of ours.
pub fn names_in(seen: &Seen, area: Rect) -> Vec<&str> {
    let all = seen.labels.iter().zip(&seen.names);
    let inside = all.filter(|((_, rect), _)| area.contains(rect.center()));
    inside.map(|(_, name)| name.as_str()).collect()
}

pub enum Landing {
    Right,
    /// Refused, or the control did not hear it.
    Nowhere,
    /// The worst mistake there is.
    Wrong(String),
}

/// Types a label and listens to what the app says it received.
pub fn land(app: &Opened, name: &str, label: &str) -> Landing {
    let before = app.said().count;
    type_letters(label);
    let mut other = None;
    let right = wait(1500, || {
        let said = app.said();
        if said.count <= before {
            return None;
        }
        if said.control == name && said.kind == "left" {
            return Some(());
        }
        if said.kind != "scroll" {
            other = Some(format!("{} {}", said.kind, said.control));
        }
        None
    });
    match (right, other) {
        (Some(()), None) => Landing::Right,
        (_, Some(other)) => Landing::Wrong(other),
        (None, None) => Landing::Nowhere,
    }
}

/// A window that is not in front, with a box that moves when it gets the focus.
pub fn tick_from_behind(eyes: &Eyes, opened: &Opened) -> Result<String, String> {
    let other = cover();
    other.put_on(Rect::sized(1500, 700, 200, 100));
    if !other.come_to_front() {
        return Err("the other window did not come to the front".into());
    }
    let asking = Asking {
        eyes,
        everywhere: true,
        area: opened.frame(),
    };
    let seen = asking.labels()?;
    let label = label_named(&seen, "Tick 2", asking.area).ok_or("no label on it")?;
    let landing = land(opened, "Tick 2", &label);
    let said = message();
    asking.close()?;
    drop(other);
    face(opened.window);
    match landing {
        Landing::Right => Ok("the right one".into()),
        Landing::Nowhere if !said.is_empty() => Ok(format!("nothing was clicked: {said:?}")),
        Landing::Nowhere => Err("nothing happened, without a word".into()),
        Landing::Wrong(other) => Err(format!("it reached {other:?}")),
    }
}

/// Browsers may answer late what is on a point. Each round goes from a button
/// that is completely covered to one that is not, which leaves the wrong answer
/// ready for the next.
pub fn half_covered(asking: Asking, app: &Opened) -> Result<String, String> {
    const TIMES: usize = 8;
    let mut landings = Landings::default();
    for _ in 0..TIMES {
        for name in ["Covered", "Half covered"] {
            face(app.window);
            asking.labels()?;
            let named = |seen: &Seen| label_named(seen, name, asking.area).is_some();
            let seen = asking.eyes.wait(1500, named).ok_or("no label on it")?;
            let label = label_named(&seen, name, asking.area).ok_or("no label on it")?;
            landings.count(name, land(app, name, &label));
            asking.close()?;
        }
    }
    let refused = landings.nowhere.iter().filter(|name| name.starts_with("Covered"));
    match (landings.right, refused.count()) {
        (TIMES, TIMES) if landings.wrong.is_empty() => Ok(format!("{TIMES} times")),
        _ => Err(format!(
            "{} right, wrong {:?}, nothing {:?}",
            landings.right, landings.wrong, landings.nowhere
        )),
    }
}

#[derive(Default)]
pub struct Landings {
    pub right: usize,
    pub nowhere: Vec<String>,
    pub wrong: Vec<String>,
}

impl Landings {
    fn count(&mut self, name: &str, landing: Landing) {
        match landing {
            Landing::Right => self.right += 1,
            Landing::Nowhere => {
                let Point { x, y } = pointer();
                self.nowhere
                    .push(format!("{name} ({:?}, pointer at {x}, {y})", message()));
            }
            Landing::Wrong(other) => self.wrong.push(format!("{name} reached {other:?}")),
        }
    }
}

/// Uses each control once, with fresh labels every time.
pub fn use_each(asking: Asking, app: &Opened, names: &[String]) -> Result<Landings, String> {
    let mut landings = Landings::default();
    for name in names {
        face(app.window);
        let seen = asking.labels().map_err(|e| format!("{e} before {name:?}"))?;
        // Late labels never change the ones on screen: the rest may be coming.
        let named = |seen: &Seen| label_named(seen, name, asking.area).is_some();
        let seen = asking.eyes.wait(1500, named).unwrap_or(seen);
        match label_named(&seen, name, asking.area) {
            Some(label) => landings.count(name, land(app, name, &label)),
            None => landings.nowhere.push(format!("{name} (no label)")),
        }
        asking.close_all()?;
    }
    Ok(landings)
}

/// Opens something of ours and labels what it shows, without closing it.
/// `around` says which labels are not of the page but of its browser.
pub fn label_what_opens(
    asking: Asking,
    app: &Opened,
    after: &After,
    around: impl Fn(&String) -> bool,
    shot: &Path,
) -> Result<String, String> {
    let open = || -> Result<Seen, String> {
        face(app.window);
        let seen = asking.labels()?;
        let label = label_named(&seen, &after.clicking, asking.area).ok_or("no label to open it with")?;
        if !matches!(land(app, &after.clicking, &label), Landing::Right) {
            return Err("it did not open".into());
        }
        // A menu with a window of its own gets them without asking. A page
        // that draws one inside itself does not.
        if asking.eyes.wait(1500, |seen| !seen.labels.is_empty()).is_none() {
            asking.press();
            asking.wait(6000)?;
        }
        pause(800);
        Ok(asking.eyes.now())
    };
    // A menu may stick out of its window.
    let whole = Rect::new(i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2);
    let missing = |seen: &Seen| compare(&after.names, names_in(seen, whole)).missing;
    let give_up = |why: String| {
        let _ = asking.close_all();
        Err(why)
    };
    let seen = open()?;
    save_screen(shot);
    let gone = missing(&seen);
    if !gone.is_empty() {
        return give_up(format!("no label for {gone:?}"));
    }
    if after.alone {
        let mut extra = compare(&after.names, names_in(&seen, asking.area)).extra;
        extra.retain(|name| !around(name));
        if !extra.is_empty() {
            return give_up(format!("labels on what is behind: {extra:?}"));
        }
    }
    // The last one: in a dialog that is the one that closes it.
    let name = after.names.last().ok_or("the list says nothing about it")?;
    let label = label_named(&seen, name, whole).ok_or("its label went away")?;
    match land(app, name, &label) {
        Landing::Right => {}
        Landing::Nowhere => return give_up(format!("{name:?} did not hear the click")),
        Landing::Wrong(other) => return give_up(format!("{name:?} reached {other:?}")),
    }
    asking.close_all()?;
    Ok(format!("{} more labels, and a click on one", after.names.len()))
}

/// The same in an app that is not ours, with a right click by keyboard on
/// whatever is nearest to its middle: only counts.
pub fn label_a_menu(asking: Asking, app: &Opened, shot: &Path) -> Result<String, String> {
    face(app.window);
    let resting = outside::menu_items(app.window);
    let seen = asking.labels()?;
    let middle = asking.area.center();
    let distance = |rect: &Rect| (rect.center().x - middle.x).abs() + (rect.center().y - middle.y).abs();
    let nearest = seen.labels.iter().min_by_key(|(_, rect)| distance(rect));
    let (label, _) = nearest.ok_or("no labels")?;
    down(VK_LSHIFT);
    type_letters(label);
    up(VK_LSHIFT);
    // Those of the menu may come before we look.
    let before = seen.labels.len();
    let done = |seen: &Seen| seen.idle || (!seen.labels.is_empty() && seen.labels.len() != before);
    asking.eyes.wait(3000, done).ok_or("the labels never went away")?;
    let refused = message();
    let mut labelled = asking.eyes.wait(2500, |seen| !seen.labels.is_empty());
    let alone = labelled.is_some();
    if !alone {
        // One drawn inside the page: they have to be asked for.
        asking.press();
        labelled = asking.wait(3000).ok();
    }
    pause(500);
    let mut open = outside::menu_items(app.window);
    open.retain(|item| !resting.contains(item));
    let seen = asking.eyes.now();
    save_screen(shot);
    asking.close_all()?;
    if open.is_empty() {
        return Err(format!("the right click opened no menu; it says {refused:?}"));
    }
    if labelled.is_none() {
        return Err(format!("a menu of {} entries got no labels", open.len()));
    }
    let places: Vec<Rect> = seen.labels.iter().map(|(_, rect)| *rect).collect();
    let served = open.iter().filter(|item| is_served(item, &places)).count();
    let how = if alone { "by themselves" } else { "when asked" };
    let detail = format!("labels on {served} of its {} entries, {how}", open.len());
    if served * 10 >= open.len() * 9 {
        Ok(detail)
    } else {
        Err(detail)
    }
}

/// Types with Ctrl and Shift held: go there, do not click.
pub fn type_moving(label: &str) {
    down(VK_LCONTROL);
    down(VK_LSHIFT);
    type_letters(label);
    up(VK_LSHIFT);
    up(VK_LCONTROL);
}

/// For apps where clicking everything is not an option: how many labels lead
/// the pointer to their element, through the same checks as a click.
pub fn reach(asking: Asking, app: &Opened, places: &[Rect]) -> (usize, usize, Vec<String>) {
    let mut missed = Vec::new();
    let step = places.len().div_ceil(30).max(1);
    let (mut good, mut tried) = (0, 0);
    for &place in places.iter().step_by(step) {
        if !asking.everywhere {
            face(app.window);
        }
        let Ok(seen) = asking.labels() else { continue };
        // What moved or went away meanwhile is not a miss.
        let label = seen.labels.iter().find(|(_, rect)| *rect == place);
        if let Some((label, _)) = label {
            tried += 1;
            type_moving(label);
            if wait(1000, || place.contains(pointer()).then_some(())).is_some() {
                good += 1;
            } else {
                // Only a place and our own words: whose it is stays unsaid.
                missed.push(format!("{place:?} {:?}", message()));
                println!("INFO  refused: {}", crate::outside::story(place));
            }
        }
        let _ = asking.close();
    }
    (good, tried, missed)
}

const MINUS: VIRTUAL_KEY = VK_OEM_MINUS;

/// Asks to scroll and picks a panel. Returns the one that will move.
fn choose_panel(eyes: &Eyes, window: HWND, pick: impl Fn(&Seen) -> Option<String>) -> Result<Rect, String> {
    face(window);
    alt(MINUS);
    let seen = eyes
        .wait(5000, |s| s.showing)
        .ok_or("nothing to scroll, it says")?;
    if seen.scrolling.is_none() {
        pause(300);
        let seen = eyes.now();
        let count = seen.labels.len();
        let Some(label) = pick(&seen) else {
            tap(VK_ESCAPE);
            return Err(format!("the panel is not among the {count} it offers"));
        };
        type_letters(&label);
    }
    let chosen = eyes.wait(1500, |s| s.scrolling.is_some());
    chosen
        .and_then(|s| s.scrolling)
        .ok_or("no panel was chosen".into())
}

pub fn scroll_ours(eyes: &Eyes, app: &Opened, panel: &str) -> Result<String, String> {
    choose_panel(eyes, app.window, |seen| label_named(seen, panel, app.frame()))?;
    tap(VK_D);
    let moved = wait(2000, || Some(app.said()).filter(|said| said.kind == "scroll"));
    pause(300);
    tap(VK_ESCAPE);
    idle(eyes)?;
    match moved {
        Some(said) if said.control == panel => Ok(format!("{panel:?} moved, and only it")),
        Some(said) => Err(format!("{:?} moved instead", said.control)),
        None => Err("no panel moved".into()),
    }
}

/// In other apps, the largest panel, and whether it looks different after.
pub fn scroll_theirs(eyes: &Eyes, app: &Opened) -> Result<String, String> {
    let largest = |seen: &Seen| {
        let all = seen.labels.iter();
        all.max_by_key(|(_, rect)| rect.area())
            .map(|(label, _)| label.clone())
    };
    let area = choose_panel(eyes, app.window, largest)?;
    pause(200);
    let before = look();
    tap(VK_D);
    // A blinking cursor or a pointer over a row is not scrolling.
    let moved = wait(2000, || {
        Some(look().difference(&before, area)).filter(|part| *part > 0.02)
    });
    tap(VK_ESCAPE);
    idle(eyes)?;
    let part = moved.ok_or_else(|| {
        let size = (area.width(), area.height());
        format!("the panel looks the same: {area:?}, {size:?}")
    })?;
    Ok(format!("{:.0} % of the panel changed", part * 100.0))
}

/// The part of the window that belongs to the app under test.
pub fn area_of(app: &App, opened: &Opened, parts: &[outside::Part]) -> Rect {
    if app.is_taskbar() {
        opened.frame()
    } else if app.is_ours() && app.is_browser() {
        outside::page(parts, opened.frame()).unwrap_or(opened.client())
    } else {
        opened.client()
    }
}
