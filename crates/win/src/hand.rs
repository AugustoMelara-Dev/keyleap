//! The thread that clicks and turns the wheel. Apart from the one that reads:
//! with every window on screen, one that does not answer must not hold back a
//! click on another.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use keyleap_core::geometry::Point;
use keyleap_core::session::{Amount, Click, Direction, Event, Refusal, Turn};
use keyleap_core::target::TargetId;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::mouse;
use crate::reader::{Answer, Shared};
use crate::tree::{Automation, Element};
use crate::verify::{safe_point, unchanged, wheel_point, window_at};
use crate::windows_list::{is_above_us, on_screen};

/// How long after a click a menu may take to show up.
const MENU_LIMIT: Duration = Duration::from_millis(600);
const MENU_PAUSE: Duration = Duration::from_millis(25);

pub(crate) enum Job {
    Click(Turn, TargetId, Click),
    ClickAt(Turn, Point, Click),
    Scroll(TargetId, Direction, Amount),
    Forget,
}

struct Hand<'a> {
    automation: Automation,
    shared: &'a Shared,
}

pub(crate) fn work(jobs: &Receiver<Job>, shared: &Shared, answer: &Answer) {
    let Ok(automation) = Automation::new() else {
        // Without UI Automation nothing can be checked, so nothing is clicked.
        shared.broken.store(true, Ordering::SeqCst);
        for job in jobs {
            if let Job::Click(turn, ..) | Job::ClickAt(turn, ..) = job {
                let why = Refusal::TimedOut;
                answer(Event::ClickRefused { turn, why });
            }
        }
        return;
    };
    let hand = Hand { automation, shared };
    for job in jobs {
        shared.clicking.store(true, Ordering::SeqCst);
        match job {
            Job::Click(turn, target, how) => {
                hand.click_and_look(turn, how, answer, || hand.click(turn, target, how));
            }
            Job::ClickAt(turn, point, how) => hand.click_and_look(turn, how, answer, || {
                if is_above_us(window_at(point)) {
                    return Err(Refusal::Elevated);
                }
                hand.claim(turn)?;
                mouse::click(point, how).then_some(()).ok_or(Refusal::Elevated)
            }),
            Job::Scroll(target, direction, amount) => hand.scroll(target, direction, amount),
            Job::Forget => shared.forget(),
        }
        shared.clicking.store(false, Ordering::SeqCst);
    }
}

impl Hand<'_> {
    fn click_and_look(
        &self,
        turn: Turn,
        how: Click,
        answer: &Answer,
        click: impl FnOnce() -> Result<(), Refusal>,
    ) {
        let before = on_screen();
        let result = click();
        self.shared.forget();
        match result {
            Ok(()) => {
                // From here on nobody has to wait for us.
                self.shared.clicking.store(false, Ordering::SeqCst);
                answer(Event::Clicked { turn });
                if !matches!(how, Click::MoveOnly | Click::Middle) && self.menu_opens(&before) {
                    answer(Event::MenuOpened { turn });
                }
            }
            Err(why) => answer(Event::ClickRefused { turn, why }),
        }
    }

    /// Takes the right to click, or fails when nobody wants it any more.
    fn claim(&self, turn: Turn) -> Result<(), Refusal> {
        let claimed = self.shared.claim(turn);
        if claimed && let Ok(mut last) = self.shared.last_click.lock() {
            *last = Some(Instant::now());
        }
        claimed.then_some(()).ok_or(Refusal::TimedOut)
    }

    fn find(&self, target: TargetId) -> Option<(Element, Vec<Element>)> {
        let elements = self.shared.elements.lock().ok()?;
        let element = elements.get(&target)?.clone();
        let others = elements.iter().filter(|&(&id, _)| id != target);
        Some((element, others.map(|(_, other)| other.clone()).collect()))
    }

    fn click(&self, turn: Turn, target: TargetId, how: Click) -> Result<(), Refusal> {
        let (element, others) = self.find(target).ok_or(Refusal::Gone)?;
        let now = unchanged(&self.automation, &element, &others)?;
        let point = safe_point(&self.automation, &element, &others)?;
        self.claim(turn)?;
        if how == Click::Left && press(&now, element.window) {
            return Ok(());
        }
        mouse::click(point, how).then_some(()).ok_or(Refusal::Elevated)
    }

    /// Looks for windows that were not there before the click and have a menu
    /// in them, and leaves them for the reader.
    fn menu_opens(&self, before: &[HWND]) -> bool {
        let started = Instant::now();
        let mut seen = before.to_vec();
        while started.elapsed() < MENU_LIMIT {
            std::thread::sleep(MENU_PAUSE);
            // The person is already doing something else.
            if self.shared.wanted.load(Ordering::SeqCst) != 0 {
                return false;
            }
            let now = on_screen();
            let new: Vec<HWND> = now.iter().copied().filter(|w| !seen.contains(w)).collect();
            let menus: Vec<HWND> = new
                .into_iter()
                .filter(|&w| self.automation.has_menu(w).unwrap_or(false))
                .collect();
            if !menus.is_empty()
                && let Ok(mut opened) = self.shared.opened.lock()
            {
                *opened = menus.into_iter().map(|w| w.0 as isize).collect();
                return true;
            }
            // One without a menu gets a second look: it may still be filling.
            if started.elapsed() > MENU_LIMIT / 2 {
                seen = now;
            }
        }
        false
    }

    fn scroll(&self, target: TargetId, direction: Direction, amount: Amount) {
        let Some((panel, others)) = self.find(target) else {
            return;
        };
        if let Some(point) = wheel_point(&self.automation, &panel, &others) {
            mouse::wheel(point, direction, amount);
        } else {
            let _ = ask_to_scroll(&panel.reference, direction, amount);
        }
    }
}

/// In WPF a layer that only decorates takes the mouse and UI Automation knows
/// nothing about it, so no check of ours can see it. There, a button gets
/// pressed itself instead of the place where it is.
fn press(element: &IUIAutomationElement, window: HWND) -> bool {
    // SAFETY: an interface of the multithreaded apartment, which is ours.
    unsafe {
        if element
            .CachedFrameworkId()
            .map_or(true, |id| String::from_utf16_lossy(&id) != "WPF")
        {
            return false;
        }
        let invoke = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId);
        let toggle = element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId);
        if invoke.is_err() && toggle.is_err() {
            return false;
        }
        // A click would also bring its window to the front.
        if window != GetForegroundWindow() {
            let _ = element.SetFocus();
        }
        invoke
            .and_then(|p| p.Invoke())
            .or_else(|_| toggle?.Toggle())
            .is_ok()
    }
}

/// For a panel that another one covers completely: no place takes the wheel.
fn ask_to_scroll(
    panel: &IUIAutomationElement,
    direction: Direction,
    amount: Amount,
) -> windows::core::Result<()> {
    /// `UIA_ScrollPatternNoScroll`: leave this direction as it is.
    const STAY: f64 = -1.0;
    let forward = matches!(direction, Direction::Down | Direction::Right);
    let vertical = matches!(direction, Direction::Up | Direction::Down);
    // SAFETY: as above.
    unsafe {
        let pattern: IUIAutomationScrollPattern = panel.GetCurrentPatternAs(UIA_ScrollPatternId)?;
        if amount == Amount::ToEnd {
            let end = if forward { 100.0 } else { 0.0 };
            let (across, down) = if vertical { (STAY, end) } else { (end, STAY) };
            return pattern.SetScrollPercent(across, down);
        }
        let step = match (amount, forward) {
            (Amount::Line, true) => ScrollAmount_SmallIncrement,
            (Amount::Line, false) => ScrollAmount_SmallDecrement,
            (_, true) => ScrollAmount_LargeIncrement,
            (_, false) => ScrollAmount_LargeDecrement,
        };
        let none = ScrollAmount_NoAmount;
        let (across, down) = if vertical { (none, step) } else { (step, none) };
        pattern.Scroll(across, down)
    }
}

/// Starts the thread. It ends when nobody can send it jobs.
pub(crate) fn start(shared: Arc<Shared>, answer: Answer) -> Option<std::sync::mpsc::Sender<Job>> {
    let (sender, jobs) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new().name("hand".into());
    let thread = thread.spawn(move || {
        work(&jobs, &shared, &answer);
    });
    thread.is_ok().then_some(sender)
}
