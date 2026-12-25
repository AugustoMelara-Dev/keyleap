//! More of what must always hold: the other ways of clicking, several windows,
//! scrolling and other scales.

use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use tagleap_core::geometry::Rect;
use tagleap_core::paint::LABEL_HEIGHT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::checks::{DOT, Report, idle, label_of, open_labels};
use crate::hands::*;
use crate::spy::{Eyes, Seen};
use crate::{apps, scale, tries};

fn has(area: Rect) -> impl Fn(&Seen) -> bool {
    move |seen| seen.labels.iter().any(|(_, rect)| *rect == area)
}

/// Tab, and then one click after another without the shortcut.
fn continuous(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    const BUTTONS: [i32; 6] = [3, 17, 42, 58, 9, 30];
    open_labels(eyes)?;
    tap(VK_TAB);
    for button in BUTTONS {
        let area = fixture.button_rect(button);
        let seen = eyes
            .wait(4000, has(area))
            .ok_or_else(|| format!("no labels before button {button}"))?;
        type_letters(&label_of(&seen, area)?);
        let wanted = format!("left {button}");
        wait(2000, || fixture.said().ends_with(&wanted).then_some(()))
            .ok_or_else(|| format!("wanted {wanted:?}, the app says {:?}", fixture.said()))?;
    }
    eyes.wait(4000, |s| !s.labels.is_empty())
        .ok_or("the labels did not come back after the last click")?;
    tap(VK_ESCAPE);
    idle(eyes)?;
    let typed = fixture.typed().chars().count();
    if typed > 0 {
        return Err(format!("{typed} keys leaked"));
    }
    Ok(format!("{} clicks in a row with one shortcut", BUTTONS.len()))
}

/// Ctrl and Shift with the last letter: the pointer goes there, nothing else.
fn move_only(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    let area = fixture.button_rect(33);
    let before = fixture.said();
    let label = label_of(&open_labels(eyes)?, area)?;
    tries::type_moving(&label);
    wait(1500, || area.contains(pointer()).then_some(())).ok_or("the pointer did not get there")?;
    idle(eyes)?;
    pause(150);
    if fixture.said() != before {
        return Err(format!("it clicked: {:?}", fixture.said()));
    }
    Ok("the pointer is on the button and nothing was clicked".into())
}

/// Two windows side by side. Each click must reach its own.
fn everywhere(eyes: &Eyes, fixture: &Fixture, out: &Path) -> Result<String, String> {
    let other = Fixture::open_next_to(&[fixture.window]);
    fixture.move_to(0, 0);
    other.move_to(950, 480);
    pause(300);
    let mut most = 0;
    for (window, quiet, button) in [(fixture, &other, 12), (&other, fixture, 40)] {
        let area = window.button_rect(button);
        let before = quiet.said();
        chord(&[VK_LMENU, VK_LSHIFT, DOT]);
        let seen = eyes
            .wait(6000, has(area))
            .ok_or_else(|| format!("button {button} got no label"))?;
        most = most.max(seen.labels.len());
        pause(60);
        save_screen(&out.join(format!("everywhere-{button}.png")));
        type_letters(&label_of(&seen, area)?);
        let wanted = format!("left {button}");
        wait(2000, || window.said().ends_with(&wanted).then_some(()))
            .ok_or_else(|| format!("wanted {wanted:?}, the window says {:?}", window.said()))?;
        idle(eyes)?;
        if quiet.said() != before {
            return Err("the other window got something too".into());
        }
    }
    Ok(format!(
        "{most} labels on every window, and each click reached its own"
    ))
}

/// One that does not answer, among the others, holds back nobody.
/// `ahead`: the one that hangs is the one in use.
fn hung_neighbour(eyes: &Eyes, fixture: &Fixture, ahead: bool) -> Result<String, String> {
    const HUNG_MS: usize = 7000;
    let other = Fixture::open_next_to(&[fixture.window]);
    fixture.move_to(0, 0);
    other.move_to(950, 480);
    face(if ahead { other.window } else { fixture.window });
    pause(300);
    let area = fixture.button_rect(12);
    let started = std::time::Instant::now();
    other.post(1, HUNG_MS);
    pause(100);
    chord(&[VK_LMENU, VK_LSHIFT, DOT]);
    let seen = eyes.wait(5000, has(area)).ok_or_else(|| {
        let seen = eyes.now();
        format!(
            "no labels on the one that answers: {} on others, showing {}, idle {}, {:?}",
            seen.labels.len(),
            seen.showing,
            seen.idle,
            message()
        )
    })?;
    type_letters(&label_of(&seen, area)?);
    wait(3000, || fixture.said().ends_with("left 12").then_some(()))
        .ok_or_else(|| format!("the click did not land: {:?}", message()))?;
    let landed = started.elapsed().as_millis();
    if landed > HUNG_MS as u128 {
        return Err("the click waited for the other window".into());
    }
    idle(eyes)?;
    Ok(format!("clicked {landed} ms after the other one hung"))
}

/// The page of the web fixture in Edge: two panels, only one may move.
fn scroll(eyes: &Eyes) -> Result<String, String> {
    let mut app = apps::find("edge").ok_or("no such app")?;
    let panel = app
        .expected()?
        .and_then(|list| list.scroll)
        .ok_or("the list names no panel")?;
    let page = app.open()?;
    tries::scroll_ours(eyes, &page, &panel)
}

fn scaled(eyes: &Eyes, fixture: &Fixture, percent: i32, out: &Path) -> Result<String, String> {
    // Programs hear about it one by one.
    pause(2000);
    let area = fixture.button_rect(14);
    let seen = open_labels(eyes)?;
    pause(60);
    save_screen(&out.join(format!("labels-{percent}.png")));
    let label = label_of(&seen, area)?;
    let height = seen.places.first().map_or(0, Rect::height);
    type_letters(&label);
    wait(1500, || fixture.said().ends_with("left 14").then_some(()))
        .ok_or_else(|| format!("the app says {:?}", fixture.said()))?;
    idle(eyes)?;
    let wanted = LABEL_HEIGHT * percent / 100;
    if (height - wanted).abs() > 1 {
        return Err(format!("labels are {height} pixels high, not {wanted}"));
    }
    Ok(format!("labels are {height} pixels high and the click lands"))
}

/// The settings window borrows the shortcuts, and then its file is in use.
fn settings_in_use(eyes: &Eyes) -> Result<String, String> {
    let config = tagleap_core::config::Config::parse("shortcut.search = Ctrl+Alt+F");
    tagleap_win::save(&config, None).map_err(|e| e.to_string())?;
    let file = tagleap_win::settings_file().ok_or("no settings file")?;
    let busy = std::fs::OpenOptions::new().read(true).share_mode(0).open(file);
    let busy = busy.map_err(|e| e.to_string())?;
    pause(300);
    tagleap_win::borrow_shortcuts();
    pause(300);
    if tagleap_win::save(&config, Some(&config)).is_ok() {
        return Err("it was saved: this check checks nothing".into());
    }
    pause(300);
    let back = open_labels(eyes).map(|_| "the shortcuts are back".to_owned());
    tap(VK_ESCAPE);
    drop(busy);
    tagleap_win::save(&config, None).map_err(|e| e.to_string())?;
    pause(300);
    idle(eyes)?;
    back
}

pub fn run(report: &mut Report, eyes: &Eyes, fixture: &Fixture, out: &Path) {
    report.check("several clicks in a row", continuous(eyes, fixture));
    report.check("only move the pointer", move_only(eyes, fixture));
    report.check("two windows", everywhere(eyes, fixture, out));
    report.check("a neighbour that hangs", hung_neighbour(eyes, fixture, false));
    report.check("the app in use hangs", hung_neighbour(eyes, fixture, true));
    report.check("scroll", scroll(eyes));
    face(fixture.window);
    for percent in [125, 150] {
        let name = format!("scale {percent} %");
        match scale::set(percent) {
            Ok(_guard) => report.check(&name, scaled(eyes, fixture, percent, out)),
            Err(why) => println!("SKIP  {name}: {why}"),
        }
    }
    pause(2000);
    face(fixture.window);
    // It has to stay in front: another window would bring them back too.
    report.check("shortcuts lent while the file is in use", settings_in_use(eyes));
}
