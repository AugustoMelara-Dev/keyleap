//! What must hold on a real desktop. Each check prints one line.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use keyleap_core::geometry::Rect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::expected::percentile;
use crate::hands::*;
use crate::modes;
use crate::spy::{Eyes, Seen, heard};

pub const DOT: VIRTUAL_KEY = VK_OEM_PERIOD;

#[derive(Default)]
pub struct Report {
    pub failed: u32,
}

impl Report {
    pub fn check(&mut self, name: &str, result: Result<String, String>) {
        match result {
            Ok(detail) => println!("PASS  {name}: {detail}"),
            Err(why) => {
                self.failed += 1;
                println!("FAIL  {name}: {why}");
                println!("      before that: {}", heard());
            }
        }
    }
}

pub fn open_labels(eyes: &Eyes) -> Result<Seen, String> {
    alt(DOT);
    eyes.wait(4000, |s| !s.labels.is_empty())
        .ok_or_else(|| "no labels".to_owned())
}

pub fn label_of(seen: &Seen, area: Rect) -> Result<String, String> {
    let found = seen.labels.iter().find(|(_, rect)| *rect == area);
    found
        .map(|(label, _)| label.clone())
        .ok_or("that button got no label".into())
}

pub fn idle(eyes: &Eyes) -> Result<(), String> {
    eyes.wait(3000, |s| s.idle)
        .map(|_| ())
        .ok_or("it never went back to idle".into())
}

/// Many clicks in a row, each on a known button, with a key typed right after.
fn many_clicks(eyes: &Eyes, fixture: &Fixture, limit: Duration, wanted: usize) -> Result<String, String> {
    let (mut done, started) = (0, Instant::now());
    let mut memory = Vec::new();
    let mut random = 7u32;
    let mut previous = 0;
    while done < wanted && started.elapsed() < limit {
        let i = done;
        random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let mut button = (random >> 16) as i32 % 60 + 1;
        // Twice in a row on the same one is a double click, as with a mouse.
        if button == previous {
            button = button % 60 + 1;
        }
        previous = button;
        let seen = open_labels(eyes).map_err(|e| format!("{e}, round {i}"))?;
        let label = label_of(&seen, fixture.button_rect(button))?;
        type_letters(&label);
        let expected = format!("{} left {button}", i + 1);
        wait(2000, || (fixture.said() == expected).then_some(())).ok_or_else(|| {
            format!(
                "round {i}: wanted {expected:?}, the app says {:?}",
                fixture.said()
            )
        })?;
        idle(eyes)?;
        done += 1;
        if i % (wanted / 10).max(1) == 0 {
            memory.push(memory_kb());
        }
    }
    let text = fixture.typed();
    if !text.is_empty() {
        return Err(format!("{} keys leaked", text.chars().count()));
    }
    Ok(format!(
        "{done} clicks, all on their button, no key leaked, {:.1} s; memory in KB along the way: {memory:?}",
        started.elapsed().as_secs_f64()
    ))
}

/// From the shortcut to the labels, at the pace of a person.
fn speed(eyes: &Eyes, rounds: usize) -> Result<String, String> {
    let mut times = Vec::new();
    for _ in 0..rounds {
        pause(250);
        let pressed = alt(DOT);
        let seen = eyes.wait(4000, |s| !s.labels.is_empty()).ok_or("no labels")?;
        times.push((seen.since.unwrap() - pressed).as_secs_f64() * 1000.0);
        tap(VK_ESCAPE);
        idle(eyes)?;
    }
    Ok(format!(
        "{} labels in p50 {:.0} ms, p95 {:.0} ms, {rounds} times",
        eyes_count(eyes)?,
        percentile(&mut times.clone(), 0.5),
        percentile(&mut times, 0.95)
    ))
}

fn eyes_count(eyes: &Eyes) -> Result<usize, String> {
    let count = open_labels(eyes)?.labels.len();
    tap(VK_ESCAPE);
    idle(eyes)?;
    Ok(count)
}

/// Opens labels, disturbs the window, types the label and expects no click.
fn no_click(eyes: &Eyes, fixture: &Fixture, button: i32, disturb: impl FnOnce()) -> Result<String, String> {
    let before = fixture.said();
    let label = label_of(&open_labels(eyes)?, fixture.button_rect(button))?;
    disturb();
    type_letters(&label);
    idle(eyes)?;
    pause(150);
    let why = message();
    if why.is_empty() {
        return Err("nothing was clicked, and it did not say why".into());
    }
    if fixture.said() == before {
        Ok(format!("nothing was clicked, and it says {why:?}"))
    } else {
        Err(format!("it clicked: {:?}", fixture.said()))
    }
}

fn click_kinds(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    for (modifier, kind) in [
        (VK_LSHIFT, "right"),
        (VK_LCONTROL, "middle"),
        (VK_LMENU, "double"),
    ] {
        let label = label_of(&open_labels(eyes)?, fixture.button_rect(8))?;
        down(modifier);
        type_letters(&label);
        up(modifier);
        let wanted = format!("{kind} 8");
        wait(1500, || fixture.said().ends_with(&wanted).then_some(()))
            .ok_or_else(|| format!("wanted {wanted:?}, the app says {:?}", fixture.said()))?;
        idle(eyes)?;
        tap(VK_ESCAPE);
        pause(80);
    }
    Ok("Shift right, Ctrl middle, Alt double".into())
}

fn keys_are_given_back(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    // The last clicked button has the focus: give it back to the text field.
    let seen = open_labels(eyes)?;
    let top = fixture.button_rect(1).top;
    let edit = seen
        .labels
        .iter()
        .find(|(_, r)| r.bottom < top && r.width() > 600);
    let label = edit
        .map(|(label, _)| label.clone())
        .ok_or("the text field got no label")?;
    // The letters after the label belong to the app, even without a pause.
    type_letters(&label);
    idle(eyes)?;
    pause(150);
    type_letters("hey");
    open_labels(eyes)?;
    tap(VK_ESCAPE);
    type_letters("you");
    idle(eyes)?;
    let text = wait(1000, || Some(fixture.typed()).filter(|t| t.len() >= 6)).unwrap_or(fixture.typed());
    fixture.clear_text();
    if text != "heyyou" {
        return Err(format!("the app received {text:?}"));
    }
    let stuck = keys_down();
    if !stuck.is_empty() {
        return Err(format!("still held: {stuck:?}"));
    }
    Ok("typed text arrives complete right after Esc, and no key stays held".into())
}

fn hung_app(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    fixture.post(1, 6000);
    pause(100);
    alt(DOT);
    pause(300);
    let pressed = Instant::now();
    tap(VK_ESCAPE);
    idle(eyes)?;
    let cancel = pressed.elapsed().as_millis();
    // And without Esc it gives up on its own.
    let started = Instant::now();
    alt(DOT);
    pause(50);
    eyes.wait(4000, |s| s.idle && !s.showing)
        .ok_or("it is still waiting")?;
    let gave_up = started.elapsed().as_millis();
    // Whatever the app was doing, we work again as soon as it does.
    wait(8000, || (fixture.typed().is_empty()).then_some(())).ok_or("the fixture never came back")?;
    pause(300);
    open_labels(eyes)?;
    tap(VK_ESCAPE);
    idle(eyes)?;
    Ok(format!(
        "Esc cancelled in {cancel} ms; alone, it gave up after {gave_up} ms"
    ))
}

fn grid(eyes: &Eyes, fixture: &Fixture, out: &Path) -> Result<String, String> {
    let button = fixture.button_rect(27);
    let middle = button.center();
    alt(VK_OEM_COMMA);
    let mut seen = eyes.wait(1000, |s| s.showing).ok_or("no grid")?;
    let mut steps = 0;
    while seen.showing {
        pause(60);
        save_screen(&out.join(format!("grid-{steps}.png")));
        // Straight to the middle of the button.
        let cell = seen.labels.iter().find(|(_, rect)| rect.contains(middle));
        let (label, area) = cell.cloned().ok_or("no cell there")?;
        type_letters(&label);
        steps += 1;
        let next = |s: &Seen| !s.showing || !s.labels.iter().any(|(_, r)| *r == area);
        seen = eyes.wait(1000, next).ok_or("the grid stopped")?;
        if button.encloses(&area) && seen.showing {
            tap(VK_RETURN);
            break;
        }
    }
    wait(1500, || fixture.said().ends_with("left 27").then_some(()))
        .ok_or_else(|| format!("the app says {:?}", fixture.said()))?;
    idle(eyes)?;
    Ok(format!("reached a button in {steps} steps"))
}

fn search(eyes: &Eyes, fixture: &Fixture, out: &Path) -> Result<String, String> {
    down(VK_LCONTROL);
    alt(VK_F);
    up(VK_LCONTROL);
    eyes.wait(4000, |s| s.showing).ok_or("no search")?;
    type_letters("but");
    pause(60);
    save_screen(&out.join("search.png"));
    type_letters("ton 31");
    pause(60);
    tap(VK_RETURN);
    wait(1500, || fixture.said().ends_with("left 31").then_some(()))
        .ok_or_else(|| format!("the app says {:?}", fixture.said()))?;
    idle(eyes)?;
    Ok("typing its name and Enter clicked it".into())
}

/// Only the menus that a click opens get labels on their own.
fn menu_by_hand(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    face(fixture.window);
    let label = label_of(&open_labels(eyes)?, fixture.button_rect(5))?;
    type_letters(&label);
    wait(1500, || fixture.said().ends_with("left 5").then_some(())).ok_or("the first click did not land")?;
    pause(700);
    alt(VK_SPACE);
    let menu = wait(1000, || windows(|w| class_of(w) == "#32768").first().copied());
    let labels = eyes.wait(2000, |s| !s.idle);
    tap(VK_ESCAPE);
    pause(100);
    tap(VK_ESCAPE);
    idle(eyes)?;
    menu.ok_or("the menu did not open")?;
    if labels.is_some() {
        return Err("it took the keyboard for a menu that nobody clicked".into());
    }
    Ok("no labels, and the keys are for the menu".into())
}

/// The shortcut again closes the labels.
fn twice(eyes: &Eyes, fixture: &Fixture) -> Result<String, String> {
    let before = fixture.said();
    open_labels(eyes)?;
    alt(DOT);
    idle(eyes)?;
    pause(100);
    if fixture.said() != before || eyes.now().showing {
        return Err("it did something else".into());
    }
    Ok("the labels went away".into())
}

pub fn run(eyes: Eyes) -> bool {
    let arguments: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(arguments.get(1).map_or("evidence", |s| s.as_str()));
    std::fs::create_dir_all(&out).unwrap();
    let rounds = arguments.get(2).and_then(|n| n.parse().ok()).unwrap_or(200);
    let mut report = Report::default();
    println!("resident at rest: {} KB private", memory_kb());

    let mut fixture = Fixture::open();
    if open_labels(&eyes).is_ok() {
        pause(60);
        save_screen(&out.join("labels.png"));
        tap(VK_ESCAPE);
    }
    report.check("speed", speed(&eyes, 40));
    report.check(
        "many clicks",
        many_clicks(&eyes, &fixture, Duration::from_secs(330), rounds),
    );
    report.check("kinds of click", click_kinds(&eyes, &fixture));
    report.check("keys are given back", keys_are_given_back(&eyes, &fixture));
    report.check(
        "window moved",
        no_click(&eyes, &fixture, 20, || {
            fixture.move_to(350, 200);
            pause(50);
        }),
    );
    report.check(
        "contents moved",
        no_click(&eyes, &fixture, 21, || {
            fixture.post(3, 0);
            pause(50);
        }),
    );
    drop(fixture);
    fixture = Fixture::open();
    report.check(
        "same place, another thing",
        no_click(&eyes, &fixture, 24, || {
            fixture.post(4, 24);
            pause(50);
        }),
    );
    report.check(
        "another one with the same name",
        no_click(&eyes, &fixture, 25, || {
            fixture.post(5, 25);
            pause(50);
        }),
    );
    report.check(
        "element gone",
        no_click(&eyes, &fixture, 22, || {
            fixture.post(2, 22);
            pause(50);
        }),
    );
    let covering = cover();
    face(fixture.window);
    let area = fixture.button_rect(23);
    report.check(
        "element covered",
        no_click(&eyes, &fixture, 23, || {
            covering.put_on(Rect::new(
                area.left - 9,
                area.top - 9,
                area.right + 9,
                area.bottom + 9,
            ));
            pause(50);
        }),
    );
    drop(covering);
    report.check("a menu opened by hand", menu_by_hand(&eyes, &fixture));
    report.check("grid", grid(&eyes, &fixture, &out));
    report.check("search", search(&eyes, &fixture, &out));
    report.check("shortcut again", twice(&eyes, &fixture));
    modes::run(&mut report, &eyes, &fixture, &out);
    report.check("app that hangs", hung_app(&eyes, &fixture));
    println!("resident after everything: {} KB private", memory_kb());
    println!("{} checks failed", report.failed);
    report.failed == 0
}
