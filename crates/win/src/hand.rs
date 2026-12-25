//! The thread that clicks and turns the wheel. Apart from the one that reads:
//! with every window on screen, one that does not answer must not hold back a
//! click on another.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use tagleap_core::geometry::{Point, Rect};
use tagleap_core::patience::Patience;
use tagleap_core::session::{Amount, Click, Direction, Event, Refusal, Turn};
use tagleap_core::target::TargetId;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::kinds::toolkit_of;
use crate::mouse;
use crate::reader::{Answer, Shared};
use crate::same::unchanged;
use crate::tree::{Automation, Element};
use crate::verify::{safe_point, wheel_point, window_at};
use crate::windows_list::{has_title_bar, is_above_us, on_screen};

/// How long after a click a menu may take to show up.
const MENU_LIMIT: Duration = Duration::from_millis(2000);
const MENU_PAUSE: Duration = Duration::from_millis(25);
/// How long its entries have to stay the same. Menus unfold little by little,
/// and one that still hides some may just be too long for the screen.
const MENU_STILL: Duration = Duration::from_millis(75);
const MENU_STILL_HIDING: Duration = Duration::from_millis(300);

pub(crate) enum Job {
    Click(Turn, TargetId, Click),
    ClickAt(Turn, Point, Click),
    Scroll(TargetId, Direction, Amount),
    Forget(Turn),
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
        // Letting go of hundreds of elements takes a while, and does not mean
        // that an app is not answering.
        let busy = !matches!(job, Job::Forget(_));
        shared.clicking.store(busy, Ordering::SeqCst);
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
            Job::Scroll(target, direction, amount) => {
                hand.scroll(target, direction, amount);
                shared.wheel.fetch_sub(1, Ordering::SeqCst);
            }
            Job::Forget(turn) => shared.forget(turn),
        }
        shared.clicking.store(false, Ordering::SeqCst);
    }
}

/// WPF moves what the focus uncovers a couple of frames later.
const REARRANGE: Duration = Duration::from_millis(100);

impl Hand<'_> {
    fn click_and_look(
        &self,
        turn: Turn,
        how: Click,
        answer: &Answer,
        click: impl FnOnce() -> Result<(), Refusal>,
    ) {
        let before = on_screen();
        let read = self.shared.owner();
        let result = click();
        match result {
            Ok(()) => {
                // From here on nobody has to wait for us.
                self.shared.clicking.store(false, Ordering::SeqCst);
                answer(Event::Clicked { turn });
                self.shared.forget(read);
                if !matches!(how, Click::MoveOnly | Click::Middle) && self.menu_opens(turn, &before) {
                    answer(Event::MenuOpened { turn });
                }
            }
            Err(why) => {
                answer(Event::ClickRefused { turn, why });
                self.shared.forget(read);
            }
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
        let mut point = safe_point(&self.automation, &element, &others)?;
        // Whatever may take its time comes before the last moment to cancel.
        let way = if how == Click::Left {
            way_to_press(&now, element.kind, element.window)
        } else {
            Way::Mouse
        };
        if matches!(way, Way::LookAgain) {
            std::thread::sleep(REARRANGE);
            unchanged(&self.automation, &element, &others)?;
            point = safe_point(&self.automation, &element, &others)?;
        }
        // Looking for the place takes long enough for a page to change. The
        // other ways do not depend on the place.
        if matches!(way, Way::Mouse) {
            unchanged(&self.automation, &element, &others)?;
        }
        self.claim(turn)?;
        let sent = match way {
            // It may have worked even if the answer never came. Trying another
            // way would be a second click.
            // SAFETY: an interface of the multithreaded apartment, which is ours.
            Way::Invoke(button) => return unsafe { button.Invoke() }.map_err(|_| Refusal::TimedOut),
            Way::Space => mouse::space(),
            Way::Mouse | Way::LookAgain => mouse::click(point, how),
        };
        sent.then_some(()).ok_or(Refusal::Elevated)
    }

    /// Looks for windows that were not there before the click and have a menu
    /// in them, waits until it has unfolded and leaves them for the reader.
    fn menu_opens(&self, turn: Turn, before: &[HWND]) -> bool {
        let started = Instant::now();
        let mut patience = Patience::new(0);
        // With one click after another, the reading that comes right after.
        let next = Turn(turn.0.wrapping_add(1));
        let mut previous = Vec::new();
        let mut since = Instant::now();
        while started.elapsed() < MENU_LIMIT {
            std::thread::sleep(MENU_PAUSE);
            // The person is already doing something else.
            let after = started.elapsed().as_millis() as u64;
            if !self.shared.wants(Turn(0)) && !self.shared.wants(next)
                || !patience.still_waits(after, last_input())
            {
                return false;
            }
            // A program or a page that opens is not a menu, and nobody asked
            // for letters there.
            let new = on_screen()
                .into_iter()
                .filter(|&w| !before.contains(&w) && !has_title_bar(w));
            let mut menus: Vec<(HWND, (Vec<Rect>, usize))> = new
                .map(|w| (w, self.automation.menu_items(w).unwrap_or_default()))
                .collect();
            menus.retain(|(_, (items, _))| !items.is_empty());
            if menus.is_empty() || menus != previous {
                previous = menus;
                since = Instant::now();
                continue;
            }
            let hides = menus.iter().any(|&(_, (_, hidden))| hidden > 0);
            if since.elapsed() < if hides { MENU_STILL_HIDING } else { MENU_STILL } {
                continue;
            }
            if self.shared.wants(next) {
                let reading = self.shared.reading.load(Ordering::SeqCst);
                if reading || self.shared.owner() != next {
                    continue;
                }
                let read = |menu: HWND| {
                    let elements = self.shared.elements.lock();
                    elements.is_ok_and(|all| all.values().any(|element| element.window == menu))
                };
                if menus.iter().any(|&(menu, _)| read(menu)) {
                    return false;
                }
            }
            if let Ok(mut opened) = self.shared.opened.lock() {
                *opened = menus.into_iter().map(|(w, _)| w.0 as isize).collect();
                if let Ok(mut watching) = self.shared.patience.lock() {
                    *watching = Some((started, patience));
                }
                return true;
            }
        }
        false
    }

    fn scroll(&self, target: TargetId, direction: Direction, amount: Amount) {
        let owner = self.shared.owner();
        if !self.shared.wants(owner) {
            return;
        }
        let Some((panel, others)) = self.find(target) else {
            return;
        };
        let point = wheel_point(&self.automation, &panel, &others);
        // Looking for the place takes a while in some apps.
        if !self.shared.wants(owner) {
            return;
        }
        match point {
            Some(point) => {
                mouse::wheel(point, direction, amount);
            }
            None => {
                let _ = ask_to_scroll(&panel.reference, direction, amount);
            }
        }
    }
}

/// When the last key or movement of the mouse was. Not which one.
pub(crate) fn last_input() -> u32 {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `last` carries its size and outlives the call.
    let _ = unsafe { GetLastInputInfo(&mut last) };
    last.dwTime
}

enum Way {
    Mouse,
    /// With the mouse, but the focus moved, and it may have moved the rest.
    LookAgain,
    Space,
    Invoke(IUIAutomationInvokePattern),
}

/// In WPF a layer that only decorates takes the mouse and UI Automation knows
/// nothing about it, so no check of ours can see it. There, a button gets
/// pressed itself instead of the place where it is.
fn way_to_press(element: &IUIAutomationElement, kind: UIA_CONTROLTYPE_ID, window: HWND) -> Way {
    /// For others, like the cell of a table, it is not the same as a click.
    const PRESSED: [UIA_CONTROLTYPE_ID; 4] = [
        UIA_ButtonControlTypeId,
        UIA_SplitButtonControlTypeId,
        UIA_HyperlinkControlTypeId,
        UIA_MenuItemControlTypeId,
    ];
    // SAFETY: an interface of the multithreaded apartment, which is ours.
    unsafe {
        if toolkit_of(element) != "WPF" {
            return Way::Mouse;
        }
        let is_in_front = || window == GetForegroundWindow();
        let invoke = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId);
        if let Ok(invoke) = invoke
            && PRESSED.contains(&kind)
        {
            // A click would also bring its window to the front.
            if !is_in_front() {
                let _ = element.SetFocus();
            }
            return Way::Invoke(invoke);
        }
        // Its pattern ticks a box without telling the program that someone
        // did. The space bar is what a person without a mouse uses.
        let toggle = element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId);
        let focused = || {
            let focused = element.CurrentHasKeyboardFocus();
            is_in_front() && focused.is_ok_and(|focus| focus.as_bool())
        };
        // From behind, the mouse brings the window along. Moving the focus first
        // could scroll its list and leave another box under the pointer.
        if toggle.is_err() || !is_in_front() || element.SetFocus().is_err() {
            return Way::Mouse;
        }
        if focused() { Way::Space } else { Way::LookAgain }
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
