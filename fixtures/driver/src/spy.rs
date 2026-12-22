//! Runs the resident on the main thread and tells the test what is on screen.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyleap::resident::Resident;
use keyleap_core::config::Config;
use keyleap_core::geometry::Rect;
use keyleap_core::session::{Event, View};
use keyleap_core::words::MenuItem;
use keyleap_win::Host;

#[derive(Clone, Default)]
pub struct Seen {
    /// Label, element.
    pub labels: Vec<(String, Rect)>,
    pub showing: bool,
    pub idle: bool,
    pub since: Option<Instant>,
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
        let labels = match front.view() {
            View::Labels { entries, .. } | View::Search { entries, .. } => {
                entries.iter().map(|e| (e.label.clone(), e.target.rect)).collect()
            }
            View::Grid(grid) => grid.cells.iter().map(|c| (c.label.clone(), c.rect)).collect(),
            _ => Vec::new(),
        };
        let showing = !matches!(front.view(), View::Nothing);
        if showing != seen.showing || labels.len() != seen.labels.len() {
            seen.since = Some(Instant::now());
        }
        *seen = Seen {
            labels,
            showing,
            idle: front.is_idle(),
            since: seen.since,
        };
    }
}

impl Host for Spy {
    fn shortcut(&mut self, index: usize) {
        self.resident.shortcut(index);
        self.look();
    }
    fn event(&mut self, event: Event) {
        self.resident.event(event);
        self.look();
    }
    fn key(&mut self, key: u32, scan: u32, up: bool) -> bool {
        let swallow = self.resident.key(key, scan, up);
        self.look();
        swallow
    }
    fn deadline(&self) -> Option<u64> {
        self.resident.deadline()
    }
    fn foreground_changed(&mut self) {
        self.resident.foreground_changed();
        self.look();
    }
    fn message_over(&mut self) {
        self.resident.message_over();
    }
    fn reload(&mut self) {
        self.resident.reload();
        self.look();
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
    keyleap_win::run(Box::new(spy));
}
