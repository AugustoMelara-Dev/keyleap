//! The thread that talks to other apps. If one of them hangs, this thread
//! hangs with it, never the app: the next reading simply starts a new one.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use keyleap_core::geometry::Point;
use keyleap_core::session::{Amount, Click, Direction, Event, Purpose, Refusal, Scope, Turn};
use keyleap_core::target::{Target, TargetId};
use windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow;

use crate::mouse;
use crate::tree::{Automation, Element, Reading};
use crate::verify::{safe_point, window_at};
use crate::windows_list::{Visible, is_above_us, process_of, visible};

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

enum Job {
    Read(Turn, Scope, Purpose),
    Click(Turn, TargetId, Click),
    ClickAt(Turn, Point, Click),
    Scroll(TargetId, Direction, Amount),
    Forget,
}

/// What the main thread changes while the reader works.
#[derive(Default)]
struct Shared {
    /// The only turn whose answer is still wanted. Zero is none.
    wanted: AtomicU32,
    busy: AtomicBool,
}

impl Shared {
    fn wants(&self, turn: Turn) -> bool {
        self.wanted.load(Ordering::SeqCst) == turn.0
    }

    /// Takes the right to click. Whoever cancels first wins.
    fn claim(&self, turn: Turn) -> bool {
        self.wanted
            .compare_exchange(turn.0, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

pub(crate) struct Reader {
    answer: Answer,
    jobs: Option<Sender<Job>>,
    shared: Arc<Shared>,
}

impl Reader {
    /// Starts the thread right away: preparing UI Automation takes longer than
    /// many readings.
    pub fn new(answer: Answer) -> Self {
        let mut reader = Reader {
            answer,
            jobs: None,
            shared: Arc::default(),
        };
        reader.start();
        reader
    }

    fn start(&mut self) {
        self.shared = Arc::default();
        self.jobs = None;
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
        }
    }

    fn send(&mut self, turn: Turn, job: Job) {
        // Still busy with something nobody wants: that app is not answering.
        if self.jobs.is_none() || self.shared.busy.load(Ordering::SeqCst) {
            self.shared.wanted.store(0, Ordering::SeqCst);
            if matches!(job, Job::Read(..)) {
                self.start();
            }
        }
        self.shared.wanted.store(turn.0, Ordering::SeqCst);
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    pub fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose) {
        self.send(turn, Job::Read(turn, scope, purpose));
    }

    pub fn click(&mut self, turn: Turn, target: TargetId, how: Click) {
        self.send(turn, Job::Click(turn, target, how));
    }

    pub fn click_at(&mut self, turn: Turn, point: Point, how: Click) {
        self.send(turn, Job::ClickAt(turn, point, how));
    }

    pub fn scroll(&self, target: TargetId, direction: Direction, amount: Amount) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Scroll(target, direction, amount));
        }
    }

    pub fn abandon(&self) {
        self.shared.wanted.store(0, Ordering::SeqCst);
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Forget);
        }
    }
}

struct Worker<'a> {
    automation: Automation,
    shared: &'a Shared,
    answer: &'a Answer,
    elements: HashMap<TargetId, Element>,
    /// Browsers already seen with a whole page: no need to wait for it again.
    awake: HashSet<u32>,
    last_click: Option<Instant>,
}

fn work(jobs: &Receiver<Job>, shared: &Shared, answer: &Answer) {
    let Ok(automation) = Automation::new() else {
        // Without UI Automation every reading fails, and says so.
        for job in jobs {
            if let Job::Read(turn, ..) | Job::Click(turn, ..) | Job::ClickAt(turn, ..) = job {
                answer(Event::ReadFailed {
                    turn,
                    why: Refusal::TimedOut,
                });
            }
        }
        return;
    };
    let mut worker = Worker {
        automation,
        shared,
        answer,
        elements: HashMap::new(),
        awake: HashSet::new(),
        last_click: None,
    };
    for job in jobs {
        shared.busy.store(true, Ordering::SeqCst);
        match job {
            Job::Read(turn, scope, purpose) => worker.read(turn, scope, purpose),
            Job::Click(turn, target, how) => {
                let result = worker.click(turn, target, how);
                worker.report(turn, result);
            }
            Job::ClickAt(turn, point, how) => {
                let result = if is_above_us(window_at(point)) {
                    Err(Refusal::Elevated)
                } else {
                    worker.send_click(turn, point, how)
                };
                worker.report(turn, result);
            }
            Job::Scroll(target, direction, amount) => worker.scroll(target, direction, amount),
            Job::Forget => worker.elements.clear(),
        }
        shared.busy.store(false, Ordering::SeqCst);
    }
}

impl Worker<'_> {
    fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose) {
        self.elements.clear();
        if let Some(rest) = self
            .last_click
            .take()
            .and_then(|c| SETTLE.checked_sub(c.elapsed()))
        {
            std::thread::sleep(rest);
        }
        let windows = visible(scope);
        let (mut unfinished, mut failure) = (Vec::new(), None);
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
            match self.automation.read(&window, purpose) {
                Ok(reading) => {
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
        match failure {
            Some(why) if self.elements.is_empty() => (self.answer)(Event::ReadFailed { turn, why }),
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
                let Ok(reading) = self.automation.read(window, purpose) else {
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

    fn found(&mut self, turn: Turn, reading: Reading, last: bool) {
        let first = self.elements.len() as u32;
        let targets = reading
            .elements
            .iter()
            .zip(first..)
            .map(|(element, id)| Target {
                id: TargetId(id),
                rect: element.area,
                name: element.name.clone(),
            })
            .collect();
        self.elements
            .extend((first..).map(TargetId).zip(reading.elements));
        (self.answer)(Event::Found { turn, targets, last });
    }

    fn click(&mut self, turn: Turn, target: TargetId, how: Click) -> Result<(), Refusal> {
        let element = self.elements.get(&target).ok_or(Refusal::Gone)?;
        let point = safe_point(&self.automation, element)?;
        self.send_click(turn, point, how)
    }

    fn send_click(&mut self, turn: Turn, point: Point, how: Click) -> Result<(), Refusal> {
        if !self.shared.claim(turn) {
            return Err(Refusal::TimedOut);
        }
        self.last_click = Some(Instant::now());
        if mouse::click(point, how) {
            Ok(())
        } else {
            Err(Refusal::Elevated)
        }
    }

    fn report(&mut self, turn: Turn, result: Result<(), Refusal>) {
        self.elements.clear();
        (self.answer)(match result {
            Ok(()) => Event::Clicked { turn },
            Err(why) => Event::ClickRefused { turn, why },
        });
    }

    fn scroll(&self, target: TargetId, direction: Direction, amount: Amount) {
        let Some(element) = self.elements.get(&target) else {
            return;
        };
        let point = element.area.center();
        if window_at(point) == element.window {
            mouse::wheel(point, direction, amount);
        }
    }
}
