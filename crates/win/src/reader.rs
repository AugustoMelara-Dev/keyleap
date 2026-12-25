//! The thread that talks to other apps. If one of them hangs, this thread
//! hangs with it, never the app: the next reading simply starts a new one.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tagleap_core::geometry::{Point, Rect};
use tagleap_core::patience::Patience;
use tagleap_core::session::{Amount, Click, Direction, Event, Purpose, Refusal, Scope, Turn};
use tagleap_core::target::{Target, TargetId};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    IsHungAppWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL,
};

use crate::hand;
use crate::tree::{Automation, Element, Reading};
use crate::windows_list::{Visible, is_above_us, process_of, screens, visible};

/// Where answers go. Called from the reader's thread.
pub(crate) type Answer = Arc<dyn Fn(Event) + Send + Sync>;

/// A browser builds its page after the first question. Keep asking this long.
const PAGE_LIMIT: Duration = Duration::from_millis(2500);
const PAGE_PAUSE: Duration = Duration::from_millis(60);
/// After a click, let the app react before reading it again.
const SETTLE: Duration = Duration::from_millis(120);
/// Threads stuck in apps that never answer. Beyond this we stop adding more.
const MAX_STUCK: usize = 8;
static ALIVE: AtomicUsize = AtomicUsize::new(0);

struct Job(Turn, Scope, Purpose);

/// What the three threads share. Whoever starts over gets a new one, so what
/// belongs to a stuck thread stays with it.
#[derive(Default)]
pub(crate) struct Shared {
    /// The only turn whose answer is still wanted. Zero is none.
    pub wanted: AtomicU32,
    pub reading: AtomicBool,
    pub clicking: AtomicBool,
    /// One of the threads could not start. The next request tries again.
    pub broken: AtomicBool,
    pub elements: Mutex<HashMap<TargetId, Element>>,
    /// The turn those elements belong to.
    owner: AtomicU32,
    pub last_click: Mutex<Option<Instant>>,
    /// Windows with a menu that the last click opened.
    pub opened: Mutex<Vec<isize>>,
    /// Since when we have looked at whether someone touches that menu.
    pub patience: Mutex<Option<(Instant, Patience)>>,
    /// Turns of the wheel that the hand has not got to yet.
    pub wheel: AtomicUsize,
}

impl Shared {
    pub fn wants(&self, turn: Turn) -> bool {
        self.wanted.load(Ordering::SeqCst) == turn.0
    }

    /// Takes the right to click. Whoever cancels first wins.
    pub fn claim(&self, turn: Turn) -> bool {
        self.wanted
            .compare_exchange(turn.0, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn owner(&self) -> Turn {
        Turn(self.owner.load(Ordering::SeqCst))
    }

    /// What was read for that turn, unless something newer took its place.
    pub fn forget(&self, turn: Turn) {
        let forgotten = match self.elements.lock() {
            Ok(mut elements) if self.owner() == turn => std::mem::take(&mut *elements),
            _ => return,
        };
        // Outside the lock: each one is a call to its app.
        drop(forgotten);
    }
}

pub(crate) struct Reader {
    answer: Answer,
    jobs: Option<Sender<Job>>,
    hand: Option<Sender<hand::Job>>,
    shared: Arc<Shared>,
    /// The turn of the last thing asked for.
    turn: Turn,
}

impl Reader {
    /// Starts the thread right away: preparing UI Automation takes longer than
    /// many readings.
    pub fn new(answer: Answer) -> Self {
        let mut reader = Reader {
            answer,
            jobs: None,
            hand: None,
            shared: Arc::default(),
            turn: Turn(0),
        };
        reader.start();
        reader
    }

    fn start(&mut self) {
        self.shared = Arc::default();
        self.jobs = None;
        self.hand = None;
        if ALIVE.load(Ordering::SeqCst) >= MAX_STUCK {
            return;
        }
        let (sender, jobs) = channel();
        let (shared, answer) = (self.shared.clone(), self.answer.clone());
        let thread = std::thread::Builder::new().name("reader".into()).spawn(move || {
            ALIVE.fetch_add(1, Ordering::SeqCst);
            work(&jobs, &shared, &answer);
            ALIVE.fetch_sub(1, Ordering::SeqCst);
        });
        if thread.is_ok() {
            self.jobs = Some(sender);
            self.hand = hand::start(self.shared.clone(), self.answer.clone());
        }
    }

    pub fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose) {
        let busy = |flag: &AtomicBool| flag.load(Ordering::SeqCst);
        // Still busy with something nobody wants: that app is not answering.
        let stuck = [&self.shared.reading, &self.shared.clicking, &self.shared.broken]
            .into_iter()
            .any(busy);
        if self.jobs.is_none() || self.hand.is_none() || stuck {
            self.shared.wanted.store(0, Ordering::SeqCst);
            self.start();
        }
        self.turn = turn;
        self.shared.wanted.store(turn.0, Ordering::SeqCst);
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job(turn, scope, purpose));
        }
    }

    pub fn click(&mut self, turn: Turn, target: TargetId, how: Click) {
        self.shared.wanted.store(turn.0, Ordering::SeqCst);
        self.ask(hand::Job::Click(turn, target, how));
    }

    pub fn click_at(&mut self, turn: Turn, point: Point, how: Click) {
        self.shared.wanted.store(turn.0, Ordering::SeqCst);
        self.ask(hand::Job::ClickAt(turn, point, how));
    }

    /// Nobody has touched the menu that the last click opened.
    pub fn hands_off(&self) -> bool {
        let Ok(mut patience) = self.shared.patience.lock() else {
            return false;
        };
        patience.as_mut().is_none_or(|(started, patience)| {
            patience.still_waits(started.elapsed().as_millis() as u64, hand::last_input())
        })
    }

    pub fn scroll(&self, target: TargetId, direction: Direction, amount: Amount) {
        /// A key kept down in a slow app would leave its panel moving on alone.
        const WAITING: usize = 2;
        if self.shared.wheel.load(Ordering::SeqCst) >= WAITING && amount != Amount::ToEnd {
            return;
        }
        self.shared.wheel.fetch_add(1, Ordering::SeqCst);
        self.ask(hand::Job::Scroll(target, direction, amount));
    }

    pub fn abandon(&self) {
        self.shared.wanted.store(0, Ordering::SeqCst);
        self.ask(hand::Job::Forget(self.turn));
    }

    fn ask(&self, job: hand::Job) {
        if let Some(hand) = &self.hand {
            let _ = hand.send(job);
        }
    }
}

/// Whether a window attends its messages right now.
fn answers(window: HWND) -> bool {
    const LIMIT_MS: u32 = 40;
    // SAFETY: an empty message with a time limit.
    let reply = unsafe {
        let (w, l) = (WPARAM(0), LPARAM(0));
        SendMessageTimeoutW(window, WM_NULL, w, l, SMTO_ABORTIFHUNG, LIMIT_MS, None)
    };
    reply.0 != 0
}

struct Worker<'a> {
    screens: Vec<Rect>,
    automation: Automation,
    shared: &'a Shared,
    answer: &'a Answer,
    /// Browsers already seen with a whole page: no need to wait for it again.
    awake: HashSet<u32>,
}

fn work(jobs: &Receiver<Job>, shared: &Shared, answer: &Answer) {
    let Ok(automation) = Automation::new() else {
        // Without UI Automation every reading fails, and says so.
        shared.broken.store(true, Ordering::SeqCst);
        for Job(turn, ..) in jobs {
            let why = Refusal::TimedOut;
            answer(Event::ReadFailed { turn, why });
        }
        return;
    };
    let mut worker = Worker {
        screens: Vec::new(),
        automation,
        shared,
        answer,
        awake: HashSet::new(),
    };
    for Job(turn, scope, purpose) in jobs {
        shared.reading.store(true, Ordering::SeqCst);
        worker.read(turn, scope, purpose);
        shared.reading.store(false, Ordering::SeqCst);
    }
}

impl Worker<'_> {
    fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose) {
        if let Ok(mut elements) = self.shared.elements.lock() {
            elements.clear();
            self.shared.owner.store(turn.0, Ordering::SeqCst);
        }
        let last = self.shared.last_click.lock().map_or(None, |mut last| last.take());
        if let Some(rest) = last.and_then(|click| SETTLE.checked_sub(click.elapsed())) {
            std::thread::sleep(rest);
        }
        let opened = self
            .shared
            .opened
            .lock()
            .map(|mut opened| std::mem::take(&mut *opened));
        let opened: Vec<HWND> = opened
            .unwrap_or_default()
            .into_iter()
            .map(|w| HWND(w as _))
            .collect();
        let mut windows = visible(scope, &opened);
        if windows.len() > 1 {
            // One that is busy must not keep the others waiting.
            windows.sort_by_cached_key(|window| !answers(window.window));
        }
        self.screens = screens(100).iter().map(|screen| screen.area).collect();
        let (mut unfinished, mut failure) = (Vec::new(), None);
        // A menu may come with other windows, like the tip of its first entry.
        // All at once they get one letter each.
        let mut together = (scope == Scope::Opened).then(Vec::new);
        let count = windows.len();
        for (i, window) in windows.into_iter().enumerate() {
            if !self.shared.wants(turn) {
                return;
            }
            if is_above_us(window.window) {
                failure.get_or_insert(Refusal::Elevated);
                continue;
            }
            // SAFETY: a handle only.
            if unsafe { IsHungAppWindow(window.window) }.as_bool() {
                failure.get_or_insert(Refusal::TimedOut);
                continue;
            }
            match self.automation.read(&window, &self.screens, purpose) {
                Ok(mut reading) => {
                    if let Some(all) = &mut together
                        && !reading.elements.is_empty()
                    {
                        all.append(&mut reading.elements);
                        continue;
                    }
                    let complete = self.is_complete(&window, &reading);
                    if !complete {
                        unfinished.push(window);
                    }
                    let last = i + 1 == count && unfinished.is_empty();
                    self.found(turn, reading, last);
                    if last {
                        return;
                    }
                }
                Err(_) => {
                    failure.get_or_insert(Refusal::TimedOut);
                }
            }
        }
        self.wait_for_pages(turn, purpose, unfinished);
        if !self.shared.wants(turn) {
            return;
        }
        if let Some(elements) = together
            && !elements.is_empty()
        {
            let incomplete = false;
            return self.found(turn, Reading { elements, incomplete }, true);
        }
        match failure {
            Some(why) if self.shared.elements.lock().is_ok_and(|e| e.is_empty()) => {
                (self.answer)(Event::ReadFailed { turn, why })
            }
            _ => self.found(
                turn,
                Reading {
                    elements: Vec::new(),
                    incomplete: false,
                },
                true,
            ),
        }
    }

    fn is_complete(&mut self, window: &Visible, reading: &Reading) -> bool {
        let process = process_of(window.window);
        if !reading.incomplete {
            self.awake.insert(process);
        }
        !reading.incomplete || self.awake.contains(&process)
    }

    fn wait_for_pages(&mut self, turn: Turn, purpose: Purpose, mut windows: Vec<Visible>) {
        let started = Instant::now();
        while !windows.is_empty() && started.elapsed() < PAGE_LIMIT && self.shared.wants(turn) {
            std::thread::sleep(PAGE_PAUSE);
            windows.retain(|window| {
                // A browser changes its root while it starts: try again.
                let Ok(reading) = self.automation.read(window, &self.screens, purpose) else {
                    return true;
                };
                let complete = self.is_complete(window, &reading);
                if self.shared.wants(turn) {
                    self.found(turn, reading, false);
                }
                !complete
            });
        }
    }

    fn found(&self, turn: Turn, reading: Reading, last: bool) {
        let Ok(mut elements) = self.shared.elements.lock() else {
            return;
        };
        // A click empties them; what comes later would only be in its way.
        if !self.shared.wants(turn) {
            return;
        }
        let first = elements.len() as u32;
        let targets = reading.elements.iter().zip(first..).map(|(element, id)| Target {
            id: TargetId(id),
            rect: element.area,
            name: element.name.clone(),
        });
        let targets = targets.collect();
        elements.extend((first..).map(TargetId).zip(reading.elements));
        drop(elements);
        (self.answer)(Event::Found { turn, targets, last });
    }
}
