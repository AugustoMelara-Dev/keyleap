//! One app of the matrix: opens it, uses it and writes down numbers.
//!
//! Leaves in the folder two pictures, `rects-<app>.json` and a line for the
//! table of all apps, `row-<app>.md`. Names are written only for the apps in
//! `fixtures/`: of the others, kinds, places and counts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tagleap_core::geometry::Rect;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use crate::apps::{self, App, Opened};
use crate::checks::Report;
use crate::expected::{Expected, compare, is_served, percentile};
use crate::hands::*;
use crate::outside::{self, Part, name_of};
use crate::spy::{Eyes, Seen};
use crate::tries::{self, Asking};

const ROUNDS: usize = 20;
/// Of what we know can be used, what must get a label.
const ENOUGH: f64 = 0.95;

/// The columns of the table, in order.
#[derive(Default)]
struct Row {
    labels: String,
    found: String,
    speed: String,
    cold: String,
    clicks: String,
    menu: String,
    scroll: String,
}

impl Row {
    fn write(&self, app: &str, out: &Path) {
        let cells = [
            &self.labels,
            &self.found,
            &self.speed,
            &self.cold,
            &self.clicks,
            &self.menu,
            &self.scroll,
        ];
        let cells = cells.map(|cell| if cell.is_empty() { "-" } else { cell.as_str() });
        let row = format!("| {app} | {} |\n", cells.join(" | "));
        let _ = std::fs::write(out.join(format!("row-{app}.md")), row);
    }
}

fn yes_or_no(result: &Result<String, String>) -> String {
    if result.is_ok() { "yes" } else { "**no**" }.to_owned()
}

/// The first labels this app ever shows, and when the last one arrived.
fn cold(asking: Asking) -> Result<(String, String), String> {
    let pressed = asking.press();
    let first = asking.wait(8000)?;
    let ms = |seen: &Seen| seen.since.map_or(0.0, |t| (t - pressed).as_secs_f64() * 1000.0);
    // Longer than we keep asking a browser for its page.
    pause(3500);
    let last = asking.eyes.now();
    if !last.showing {
        return Err("the labels went away on their own".into());
    }
    asking.close()?;
    let detail = format!(
        "{} labels after {:.0} ms, {} after {:.0} ms",
        first.labels.len(),
        ms(&first),
        last.labels.len(),
        ms(&last)
    );
    Ok((format!("{:.0} / {:.0}", ms(&first), ms(&last)), detail))
}

fn speed(asking: Asking) -> Result<(f64, f64), String> {
    let mut times = Vec::new();
    for round in 0..ROUNDS {
        pause(250);
        let pressed = asking.press();
        let seen = asking.wait(4000).map_err(|e| format!("{e}, round {round}"))?;
        times.push((seen.since.unwrap() - pressed).as_secs_f64() * 1000.0);
        asking.close()?;
    }
    Ok((percentile(&mut times.clone(), 0.5), percentile(&mut times, 0.95)))
}

fn json(rect: &Rect) -> String {
    format!("[{},{},{},{}]", rect.left, rect.top, rect.right, rect.bottom)
}

/// What an app says can be used, seen through its window.
fn usable(parts: &[Part], area: Rect) -> Vec<(&'static str, Rect)> {
    let inside = parts.iter().filter(|part| part.usable);
    let clipped = inside.map(|part| (name_of(part.kind), part.rect.intersect(&area)));
    clipped
        .filter(|(_, rect)| rect.width() >= 3 && rect.height() >= 3)
        .collect()
}

/// The kind of what a label is on: the part whose place is most like it.
fn kind_at(parts: &[Part], place: &Rect, area: &Rect) -> &'static str {
    let likeness = |part: &Part| {
        let rect = part.rect.intersect(area);
        let shared = rect.intersect(place).area() * 1000;
        shared / (rect.area() + place.area() - shared / 1000).max(1)
    };
    let best = parts.iter().max_by_key(|part| (likeness(part), part.usable));
    best.filter(|part| likeness(part) > 500)
        .map_or("unknown", |part| name_of(part.kind))
}

fn write_places(path: &Path, labels: &[(&str, &'static str, Rect, Rect)], without: &[(&'static str, Rect)]) {
    let labels: Vec<String> = labels
        .iter()
        .map(|(label, kind, rect, place)| {
            let (rect, place) = (json(rect), json(place));
            format!("{{\"label\":\"{label}\",\"kind\":\"{kind}\",\"element\":{rect},\"drawn\":{place}}}")
        })
        .collect();
    let without: Vec<String> = without
        .iter()
        .map(|(kind, rect)| format!("{{\"kind\":\"{kind}\",\"element\":{}}}", json(rect)))
        .collect();
    let text = format!(
        "{{\"labels\":[\n{}\n],\n\"usable_without_label\":[\n{}\n]}}\n",
        labels.join(",\n"),
        without.join(",\n")
    );
    let _ = std::fs::write(path, text);
}

struct Case<'a> {
    app: &'a App,
    opened: &'a Opened,
    expected: Option<Expected>,
    asking: Asking<'a>,
    out: &'a Path,
}

impl Case<'_> {
    fn file(&self, kind: &str, end: &str) -> PathBuf {
        self.out.join(format!("{kind}-{}.{end}", self.app.name))
    }

    /// Pictures, places, and who got a label.
    fn count(&mut self, report: &mut Report, row: &mut Row) -> Result<Vec<Rect>, String> {
        self.asking.labels()?;
        pause(800);
        let seen = self.asking.eyes.now();
        save_screen(&self.file("labels", "png"));
        self.asking.close()?;
        pause(200);
        save_screen(&self.file("plain", "png"));
        let parts = outside::read(self.opened.window)?;
        self.asking.area = tries::area_of(self.app, self.opened, &parts);
        let area = self.asking.area;

        let whole = self.opened.frame();
        let labels: Vec<_> = seen
            .labels
            .iter()
            .zip(&seen.places)
            .filter(|((_, rect), _)| whole.contains(rect.center()))
            .map(|((label, rect), place)| (label.as_str(), kind_at(&parts, rect, &whole), *rect, *place))
            .collect();
        let places: Vec<Rect> = labels.iter().map(|(_, _, rect, _)| *rect).collect();
        let usable = usable(&parts, whole);
        let without: Vec<_> = usable
            .iter()
            .filter(|(_, rect)| !is_served(rect, &places))
            .copied()
            .collect();
        write_places(&self.file("rects", "json"), &labels, &without);
        let mut kinds: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for (_, kind, ..) in &labels {
            kinds.entry(kind).or_default().0 += 1;
        }
        for (kind, _) in &without {
            kinds.entry(kind).or_default().1 += 1;
        }
        println!("INFO  by kind, labels and usable without one:");
        for (kind, (with, without)) in &kinds {
            println!("        {kind}: {with}, {without}");
        }
        row.labels = labels.len().to_string();

        let Some(expected) = &self.expected else {
            // Nobody listed these by hand: this is only what the app says.
            let served = usable.len() - without.len();
            row.found = format!("{served} of {} (its own word)", usable.len());
            println!(
                "INFO  the app says {} parts can be used, {served} have a label",
                usable.len()
            );
            return Ok(places);
        };
        let score = compare(&expected.window, tries::names_in(&seen, area));
        let (wanted, missing) = (expected.window.len(), score.missing.len());
        row.found = format!("{} of {wanted}", wanted - missing);
        let detail = format!("{} of {wanted}, missing {:?}", wanted - missing, score.missing);
        let enough = (wanted - missing) as f64 >= wanted as f64 * ENOUGH;
        report.check(
            "labels where expected",
            if enough { Ok(detail) } else { Err(detail) },
        );
        let (dead, others): (Vec<_>, Vec<_>) = score
            .extra
            .into_iter()
            .partition(|name| expected.never.contains(name));
        report.check(
            "no labels on what cannot be used",
            if dead == expected.known_label {
                Ok(format!("only the known ones: {dead:?}"))
            } else {
                Err(format!(
                    "{dead:?}, and the known ones are {:?}",
                    expected.known_label
                ))
            },
        );
        println!("INFO  {} labels beyond the list: {others:?}", others.len());
        // A label on something covered is a nuisance. Clicking its cover is not.
        if !dead.is_empty() {
            let tried = tries::use_each(self.asking, self.opened, &dead)?;
            let harmless = tried.wrong.is_empty() && tried.right == expected.known_click.len();
            let detail = format!(
                "refused {:?}, wrong {:?}, reached {}, known {:?}",
                tried.nowhere, tried.wrong, tried.right, expected.known_click
            );
            report.check(
                "and those do nothing",
                if harmless { Ok(detail) } else { Err(detail) },
            );
        }
        Ok(places)
    }

    fn click(&self, report: &mut Report, row: &mut Row, places: &[Rect]) {
        let Some(expected) = &self.expected else {
            let (good, tried, missed) = tries::reach(self.asking, self.opened, places);
            row.clicks = format!("{good} of {tried} (pointer only)");
            let detail = format!("the pointer reached {good} of {tried} elements; not {missed:?}");
            let enough = tried > 0 && good as f64 >= tried as f64 * ENOUGH;
            report.check(
                "labels lead to their element",
                if enough { Ok(detail) } else { Err(detail) },
            );
            return;
        };
        let all = expected.window.len();
        let result = tries::use_each(self.asking, self.opened, &expected.window).and_then(|landings| {
            row.clicks = format!("{} of {all}", landings.right);
            if !landings.wrong.is_empty() {
                row.clicks += &format!(", **{} wrong**", landings.wrong.len());
            }
            let detail = format!(
                "{} of {all} reached, nothing happened in {:?}, wrong {:?}",
                landings.right, landings.nowhere, landings.wrong
            );
            let good = landings.wrong.is_empty() && landings.right as f64 >= all as f64 * ENOUGH;
            if good { Ok(detail) } else { Err(detail) }
        });
        if row.clicks.is_empty() {
            row.clicks = "**stopped**".into();
        }
        report.check("each control answers to its label", result);
    }

    fn rest(&self, report: &mut Report, row: &mut Row) {
        if let Some(expected) = &self.expected {
            for after in &expected.after {
                let shot = self.file(&format!("open-{}", after.clicking.replace(' ', "-")), "png");
                let result = {
                    let around = |name: &String| self.app.is_browser() && !expected.window.contains(name);
                    tries::label_what_opens(self.asking, self.opened, after, around, &shot)
                };
                if !after.alone {
                    row.menu = yes_or_no(&result);
                }
                report.check(&format!("labels over what {:?} opens", after.clicking), result);
            }
            if let Some(panel) = &expected.scroll {
                let result = tries::scroll_ours(self.asking.eyes, self.opened, panel);
                row.scroll = yes_or_no(&result);
                report.check("scroll", result);
            }
            return;
        }
        if self.app.has_menu {
            let result = tries::label_a_menu(self.asking, self.opened, &self.file("menu", "png"));
            row.menu = yes_or_no(&result);
            report.check("labels over an open menu", result);
        }
        if self.app.scrolls {
            let result = tries::scroll_theirs(self.asking.eyes, self.opened);
            row.scroll = yes_or_no(&result);
            report.check("scroll", result);
        }
    }
}

fn measure(app: &mut App, eyes: &Eyes, out: &Path, report: &mut Report, row: &mut Row) -> Result<(), String> {
    let expected = app.expected()?;
    let opened = app.open()?;
    let asking = Asking {
        eyes,
        everywhere: app.is_taskbar(),
        area: opened.frame(),
    };
    match cold(asking) {
        Ok((short, detail)) => {
            row.cold = short;
            report.check("first time", Ok(detail));
        }
        Err(why) => {
            row.cold = "**none**".into();
            report.check("first time", Err(why));
        }
    }
    row.write(app.name, out);
    if app.name.ends_with("-changes") {
        crate::changes::run(asking, &opened, report);
        return Ok(());
    }
    let mut case = Case {
        app,
        opened: &opened,
        expected,
        asking,
        out,
    };
    let places = case.count(report, row)?;
    row.write(app.name, out);
    let speed = speed(asking);
    if let Ok((half, most)) = &speed {
        row.speed = format!("{half:.0} / {most:.0}");
    }
    let speed = speed.map(|(half, most)| format!("p50 {half:.0} ms, p95 {most:.0} ms, {ROUNDS} times"));
    report.check("speed", speed);
    row.write(app.name, out);
    crate::probe::run(opened.window);
    if app.name == "wpf" {
        let result = tries::tick_from_behind(eyes, &opened);
        report.check("a box that moves with the focus, from behind", result);
    }
    if app.name == "edge" || app.name == "chrome" {
        let result = tries::half_covered(asking, &opened);
        report.check("a button half covered, again and again", result);
    }
    case.click(report, row, &places);
    row.write(app.name, out);
    case.rest(report, row);
    Ok(())
}

pub fn run(eyes: Eyes) -> bool {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, _, out, name] = arguments.as_slice() else {
        println!("driver matrix <folder> <app>");
        return false;
    };
    let out = Path::new(out);
    std::fs::create_dir_all(out).unwrap();
    let Some(mut app) = apps::find(name) else {
        println!("FAIL  there is no app called {name:?}");
        return false;
    };
    println!("== {name}");
    let (mut report, mut row) = (Report::default(), Row::default());
    let result = measure(&mut app, &eyes, out, &mut report, &mut row);
    if let Err(why) = result {
        report.check("the whole round", Err(why));
        save_screen(&out.join(format!("stopped-{name}.png")));
        tap(VK_ESCAPE);
    }
    row.write(name, out);
    println!("{} checks failed", report.failed);
    report.failed == 0
}
