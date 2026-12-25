//! The message loop. One hidden window receives everything: shortcuts, answers
//! from the reader, timers and news about other windows.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use tagleap_core::session::Event;
use tagleap_core::words::MenuItem;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

use crate::keyboard::ESCAPE_ID;
use crate::mouse;
use crate::reader::Answer;
use crate::tray;

/// What the app does with the news. Everything arrives on the main thread.
pub trait Host {
    /// One of the shortcuts, by its place in the list.
    fn shortcut(&mut self, index: usize);
    fn event(&mut self, event: Event);
    /// True when the app below must not see the key.
    fn key(&mut self, key: u32, scan: u32, up: bool) -> bool;
    /// When to call `event(Tick)`, in `now()` time.
    fn deadline(&self) -> Option<u64>;
    /// Another window came to the front.
    fn foreground_changed(&mut self);
    /// A message has been up long enough.
    fn message_over(&mut self);
    /// The settings file changed.
    fn reload(&mut self);
    /// Lets go of the shortcuts until `reload` or another window in front.
    fn lend(&mut self);
    /// 1 when paused; otherwise a bit for each shortcut that is taken, from bit
    /// 1, and `SHOWING`.
    fn status(&self) -> u32;
    fn menu(&self) -> Vec<(MenuItem, &'static str)>;
    fn chosen(&mut self, item: MenuItem);
    /// The taskbar started again and lost its icons.
    fn taskbar_restarted(&mut self);
    /// Monitors, scales or theme are different.
    fn display_changed(&mut self);
    /// The lock screen, or the one that asks for a password: other keyboards.
    fn desktop_switched(&mut self);
}

/// Code, scan code, released, and whether it is one of the extended keys.
type PhysicalKey = (u32, u32, bool, bool);
type News = Box<dyn FnOnce(&mut dyn Host)>;

thread_local! {
    static HOST: RefCell<Option<Box<dyn Host>>> = const { RefCell::new(None) };
    static ANSWERS: RefCell<Option<Receiver<Event>>> = const { RefCell::new(None) };
    /// Keys that arrived while the host was busy with something else.
    static LATE_KEYS: RefCell<Vec<PhysicalKey>> = const { RefCell::new(Vec::new()) };
    /// The same, for everything else.
    static LATE_NEWS: RefCell<Vec<News>> = const { RefCell::new(Vec::new()) };
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
    static WATCHED: Cell<(isize, RECT)> = const { Cell::new((0, RECT { left: 0, top: 0, right: 0, bottom: 0 })) };
    static WINDOW: Cell<isize> = const { Cell::new(0) };
}

const ANSWER: u32 = WM_APP + 1;
const LATE_KEY: u32 = WM_APP + 2;
pub(crate) const TRAY: u32 = WM_APP + 3;
/// From the settings window, which is another process.
pub(crate) const RELOAD: u32 = WM_APP + 4;
pub(crate) const STATUS: u32 = WM_APP + 5;
/// In the answer to `STATUS`: there are labels on screen.
pub const SHOWING: u32 = 1 << 16;
/// `NIN_SELECT | NINF_KEY`, which the bindings leave out.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// The settings window wants to hear a shortcut.
pub(crate) const LEND: u32 = WM_APP + 6;
pub(crate) const SHOW_TRAY: u32 = WM_APP + 7;
const LATE_NEWS_CAME: u32 = WM_APP + 8;
const TIMER: usize = 1;
const MESSAGE_TIMER: usize = 2;
/// Enough to read one short line.
const MESSAGE_MS: u32 = 2200;

pub(crate) fn end_message_later(window: HWND) {
    // SAFETY: a window of this thread.
    unsafe { SetTimer(Some(window), MESSAGE_TIMER, MESSAGE_MS, None) };
}

/// Milliseconds since the app started.
pub fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The hidden window and the way back to it from other threads.
pub(crate) struct Mailbox {
    pub window: HWND,
    pub answer: Answer,
}

pub(crate) fn open_mailbox() -> Result<Mailbox> {
    // SAFETY: the class outlives the process and `window_proc` is static.
    let window = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        TASKBAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("TagLeapHost"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("TagLeapHost"),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?
    };
    let (sender, receiver): (Sender<Event>, _) = channel();
    ANSWERS.set(Some(receiver));
    WINDOW.set(window.0 as isize);
    let handle = window.0 as isize;
    let answer = Arc::new(move |event| {
        let _ = sender.send(event);
        // SAFETY: posting to a window that is gone only fails.
        let _ = unsafe { PostMessageW(Some(HWND(handle as _)), ANSWER, WPARAM(0), LPARAM(0)) };
    });
    Ok(Mailbox { window, answer })
}

/// Ends `run`.
pub fn quit() {
    // SAFETY: plain call.
    unsafe { PostQuitMessage(0) }
}

/// Runs until `WM_QUIT`.
pub fn run(host: Box<dyn Host>) {
    HOST.set(Some(host));
    // SAFETY: both callbacks are static and the hooks are removed below, on
    // this thread; `message` outlives each call.
    unsafe {
        let front = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_front),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let desktop = SetWinEventHook(
            EVENT_SYSTEM_DESKTOPSWITCH,
            EVENT_SYSTEM_DESKTOPSWITCH,
            None,
            Some(on_desktop),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        let _ = UnhookWinEvent(front);
        let _ = UnhookWinEvent(desktop);
    }
    tray::remove(HWND(WINDOW.get() as _));
    HOST.take();
}

/// Tells the host when a window moves or changes size, while it exists.
pub(crate) struct Watch(HWINEVENTHOOK);

impl Watch {
    pub fn start(window: HWND) -> Self {
        WATCHED.set((window.0 as isize, frame_of(window)));
        let mut process = 0;
        // SAFETY: `on_move` is static, and the hook goes away on this thread when dropped.
        unsafe {
            let thread = GetWindowThreadProcessId(window, Some(&mut process));
            Watch(SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(on_move),
                process,
                thread,
                WINEVENT_OUTOFCONTEXT,
            ))
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: created by `start` on this thread, removed once.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

fn frame_of(window: HWND) -> RECT {
    let mut frame = RECT::default();
    // SAFETY: `frame` outlives the call.
    let _ = unsafe { GetWindowRect(window, &mut frame) };
    frame
}

unsafe extern "system" fn on_move(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let (watched, frame) = WATCHED.get();
    // Everything inside the window reports here too; only the frame matters.
    if object == OBJID_WINDOW.0 && window.0 as isize == watched && frame != frame_of(window) {
        WATCHED.set((watched, frame_of(window)));
        tell_host(|host| host.event(Event::WindowMoved));
    }
}

fn with_host(act: impl FnOnce(&mut dyn Host)) {
    HOST.with(|host| {
        let Ok(mut host) = host.try_borrow_mut() else {
            return;
        };
        let Some(host) = host.as_deref_mut() else { return };
        act(host);
        let window = HWND(WINDOW.get() as _);
        // SAFETY: a window of this thread.
        unsafe {
            match host.deadline() {
                Some(due) => {
                    SetTimer(Some(window), TIMER, due.saturating_sub(now()).max(1) as u32, None);
                }
                None => {
                    let _ = KillTimer(Some(window), TIMER);
                }
            }
        }
    });
}

/// News for the host now, or as soon as it finishes what it is doing. Windows
/// calls us in the middle of some of its functions.
fn tell_host(act: impl FnOnce(&mut dyn Host) + 'static) {
    if HOST.with(|host| host.try_borrow_mut().is_ok()) {
        with_host(act);
    } else {
        LATE_NEWS.with_borrow_mut(|news| news.push(Box::new(act)));
        post(LATE_NEWS_CAME);
    }
}

fn post(message: u32) {
    // SAFETY: a window of this thread.
    let _ = unsafe { PostMessageW(Some(HWND(WINDOW.get() as _)), message, WPARAM(0), LPARAM(0)) };
}

/// From the keyboard hook. True when the app below must not see the key.
pub(crate) fn key(key: PhysicalKey) -> bool {
    let (code, scan, up, _) = key;
    let mut swallow = None;
    // One at a time: a key never passes the ones that came before.
    if LATE_KEYS.with_borrow(Vec::is_empty) {
        with_host(|host| swallow = Some(host.key(code, scan, up)));
    }
    swallow.unwrap_or_else(|| {
        // Kept until the host can say whose it is.
        LATE_KEYS.with_borrow_mut(|keys| keys.push(key));
        post(LATE_KEY);
        true
    })
}

unsafe extern "system" fn on_desktop(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    tell_host(|host| host.desktop_switched());
}

unsafe extern "system" fn on_front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    tell_host(|host| host.foreground_changed());
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY if wparam.0 >= ESCAPE_ID as usize => tell_host(|host| {
            use tagleap_core::keys::{Code, Key};
            host.event(Event::Key(Key::of(Code::Escape)));
        }),
        WM_HOTKEY => tell_host(move |host| host.shortcut(wparam.0)),
        WM_TIMER if wparam.0 == MESSAGE_TIMER => {
            // SAFETY: a window of this thread.
            let _ = unsafe { KillTimer(Some(window), MESSAGE_TIMER) };
            tell_host(|host| host.message_over());
        }
        WM_TIMER => tell_host(|host| host.event(Event::Tick)),
        ANSWER => {
            let events: Vec<Event> =
                ANSWERS.with_borrow(|answers| answers.iter().flat_map(|a| a.try_iter()).collect());
            for event in events {
                tell_host(move |host| host.event(event));
            }
        }
        LATE_KEY => {
            for (code, scan, up, extended) in LATE_KEYS.take() {
                let mut ours = false;
                with_host(|host| ours = host.key(code, scan, up));
                if !ours {
                    mouse::give_back(code, scan, up, extended);
                }
            }
        }
        LATE_NEWS_CAME => LATE_NEWS.take().into_iter().for_each(with_host),
        SHOW_TRAY => tray::show(window),
        LEND => tell_host(|host| host.lend()),
        RELOAD => tell_host(|host| host.reload()),
        STATUS => {
            let mut status = 1;
            with_host(|host| status = host.status());
            return LRESULT(status as isize);
        }
        TRAY => match lparam.0 as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT => with_host(|host| host.chosen(MenuItem::Settings)),
            WM_CONTEXTMENU => {
                let mut items = Vec::new();
                with_host(|host| items = host.menu());
                let names: Vec<&str> = items.iter().map(|(_, name)| *name).collect();
                // Outside `with_host`: the menu runs its own message loop.
                if let Some(chosen) = tray::choose(window, &names) {
                    with_host(|host| host.chosen(items[chosen].0));
                }
            }
            _ => {}
        },
        _ if message == TASKBAR.get() && message != 0 => tell_host(|host| host.taskbar_restarted()),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => tell_host(|host| host.display_changed()),
        WM_DESTROY => {
            // SAFETY: plain call.
            unsafe { PostQuitMessage(0) }
        }
        // SAFETY: forwards the untouched arguments.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
