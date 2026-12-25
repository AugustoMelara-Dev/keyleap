//! Runs the resident on the main thread and tells the test what is on screen.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tagleap::resident::Resident;
use tagleap_core::config::Config;
use tagleap_core::geometry::Rect;
use tagleap_core::session::{Entry, Event, View};
use tagleap_core::target::ForeignText;
use tagleap_core::words::MenuItem;
use tagleap_win::Host;

#[derive(Clone, Default)]
pub struct Seen {
    /// Label, element.
    pub labels: Vec<(String, Rect)>,
    /// What each of those elements is called. It may belong to another app:
    /// compare it, never print it.
    pub names: Vec<ForeignText>,
    /// Where each label is drawn.
    pub places: Vec<Rect>,
    /// The panel the keys move.
    pub scrolling: Option<Rect>,
    pub showing: bool,
    pub idle: bool,
    pub since: Option<Instant>,
}

/// What reached the resident lately and when, to explain a failure. Only which
/// kind of thing it was: never a key, a letter or a name.
static HEARD: Mutex<Vec<(Instant, &'static str)>> = Mutex::new(Vec::new());

fn hear(what: &'static str) {
    const ENOUGH: usize = 24;
    let mut heard = HEARD.lock().unwrap();
    if heard.len() == ENOUGH {
        heard.remove(0);
    }
    heard.push((Instant::now(), what));
}

/// Milliseconds before now, and what happened.
pub fn heard() -> String {
    let heard = HEARD.lock().unwrap();
    let each = heard
        .iter()
        .map(|(at, what)| format!("-{} {what}", at.elapsed().as_millis()));
    each.collect::<Vec<_>>().join(", ")
}

fn kind_of(event: &Event) -> &'static str {
    match event {
        Event::Activate { .. } => "activate",
        Event::Found { last: true, .. } => "found, last",
        Event::Found { .. } => "found",
        Event::ReadFailed { .. } => "read failed",
        Event::Key(_) => "key",
        Event::ScreenChanged => "screen changed",
        Event::WindowMoved => "window moved",
        Event::Clicked { .. } => "clicked",
        Event::MenuOpened { .. } => "menu opened",
        Event::ClickRefused { .. } => "click refused",
        Event::CaptureLost(_) => "capture lost",
        Event::Tick => "tick",
        Event::Stop => "stop",
    }
}

#[derive(Clone, Default)]
pub struct Eyes(Arc<Mutex<Seen>>);

impl Eyes {
    pub fn now(&self) -> Seen {
        self.0.lock().unwrap().clone()
    }

    pub fn wait(&self, limit_ms: u64, check: impl Fn(&Seen) -> bool) -> Option<Seen> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(limit_ms) {
            let seen = self.now();
            if check(&seen) {
                return Some(seen);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }
}

struct Spy {
    resident: Resident,
    eyes: Eyes,
}

impl Spy {
    fn look(&self) {
        let front = self.resident.front();
        let mut seen = self.eyes.0.lock().unwrap();
        let entries: &[Entry] = match front.view() {
            View::Labels { entries, .. } | View::Search { entries, .. } => entries,
            _ => &[],
        };
        let labels: Vec<_> = match front.view() {
            View::Grid(grid) => grid.cells.iter().map(|c| (c.label.clone(), c.rect)).collect(),
            _ => entries.iter().map(|e| (e.label.clone(), e.target.rect)).collect(),
        };
        let scrolling = match front.view() {
            View::Scroll { area } => Some(area),
            _ => None,
        };
        let showing = !matches!(front.view(), View::Nothing);
        if showing != seen.showing || labels.len() != seen.labels.len() {
            seen.since = Some(Instant::now());
        }
        *seen = Seen {
            labels,
            names: entries.iter().map(|e| e.target.name.clone()).collect(),
            places: entries.iter().map(|e| e.place).collect(),
            scrolling,
            showing,
            idle: front.is_idle(),
            since: seen.since,
        };
    }
}

impl Host for Spy {
    fn shortcut(&mut self, index: usize) {
        hear("shortcut");
        self.resident.shortcut(index);
        self.look();
    }
    fn event(&mut self, event: Event) {
        hear(kind_of(&event));
        self.resident.event(event);
        self.look();
    }
    fn key(&mut self, key: u32, scan: u32, up: bool) -> bool {
        let swallow = self.resident.key(key, scan, up);
        hear(if up { "key up" } else { "key down" });
        self.look();
        swallow
    }
    fn deadline(&self) -> Option<u64> {
        self.resident.deadline()
    }
    fn foreground_changed(&mut self) {
        hear("front");
        self.resident.foreground_changed();
        self.look();
    }
    fn message_over(&mut self) {
        self.resident.message_over();
    }
    fn desktop_switched(&mut self) {
        hear("desktop");
        self.resident.desktop_switched();
        self.look();
    }
    fn reload(&mut self) {
        hear("reload");
        self.resident.reload();
        self.look();
    }
    fn lend(&mut self) {
        hear("lend");
        self.resident.lend();
    }
    fn status(&self) -> u32 {
        self.resident.status()
    }
    fn menu(&self) -> Vec<(MenuItem, &'static str)> {
        self.resident.menu()
    }
    fn chosen(&mut self, item: MenuItem) {
        self.resident.chosen(item);
        self.look();
    }
    fn taskbar_restarted(&mut self) {
        self.resident.taskbar_restarted();
    }
    fn display_changed(&mut self) {
        hear("display");
        self.resident.display_changed();
        self.look();
    }
}

/// Runs `test` next to a live resident and exits with its verdict.
pub fn start(test: fn(Eyes) -> bool) {
    let resident =
        Resident::new(Config::parse("shortcut.search = Ctrl+Alt+F")).expect("the resident could not start");
    let eyes = Eyes::default();
    let spy = Spy {
        resident,
        eyes: eyes.clone(),
    };
    spy.look();
    std::thread::spawn(move || {
        let passed = std::panic::catch_unwind(|| test(eyes)).unwrap_or(false);
        std::process::exit(if passed { 0 } else { 1 });
    });
    tagleap_win::run(Box::new(spy));
}
