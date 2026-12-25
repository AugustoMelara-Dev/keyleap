//! Which windows are on screen, in what order, and on which monitors.

use tagleap_core::geometry::{Rect, Screen};
use tagleap_core::session::{Rights, Scope};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

pub(crate) fn rect_of(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

/// A window to read, and what is in front of it.
pub(crate) struct Visible {
    pub window: HWND,
    pub area: Rect,
    pub in_front: Vec<Rect>,
}

/// Marks the window of the first run.
pub(crate) const LESSON: PCWSTR = w!("TagLeapLesson");

/// Whether the person is learning right now, in our own first run.
pub fn is_lesson_in_front() -> bool {
    // SAFETY: nothing to break: it only asks.
    is_lesson(unsafe { GetForegroundWindow() })
}

pub(crate) fn is_lesson(window: HWND) -> bool {
    // SAFETY: a static name and a handle that may be gone, which only fails.
    unsafe { !GetPropW(window, LESSON).is_invalid() }
}

/// Every monitor with its scale, times what the person chose.
pub fn screens(size: i32) -> Vec<Screen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let (mut x, mut y) = (96, 96);
        // SAFETY: `list` is the vector passed to EnumDisplayMonitors below, and
        // the callback only runs during that call.
        unsafe {
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let list = &mut *(list.0 as *mut Vec<(Rect, u32)>);
            if let Some(area) = monitor_area(monitor) {
                list.push((area, x));
            }
        }
        true.into()
    }
    let mut found: Vec<(Rect, u32)> = Vec::new();
    // SAFETY: `found` outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut found as isize)) };
    found
        .into_iter()
        .map(|(area, dpi)| Screen {
            area,
            scale: dpi as i32 * size / 96,
        })
        .collect()
}

fn monitor_area(monitor: HMONITOR) -> Option<Rect> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` carries its size and outlives the call.
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then(|| rect_of(info.rcMonitor))
}

/// The monitor with the window in use: where the grid starts.
pub fn screen_under_foreground() -> Rect {
    // SAFETY: handles only; a missing window falls back to the main monitor.
    let monitor = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
    monitor_area(monitor).unwrap_or_default()
}

pub(crate) fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

pub(crate) fn class_of(window: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..length])
}

fn is_on_screen(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: handles only, and `cloaked` is the four bytes the attribute takes.
    unsafe {
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        // Click-through windows, ours included, are not in anyone's way.
        let see_through = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
        cloaked == 0 && !see_through && IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool()
    }
}

/// A window like any other, which has a menu of its own behind its icon.
pub(crate) fn has_title_bar(window: HWND) -> bool {
    // SAFETY: a plain question.
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    style & WS_CAPTION.0 == WS_CAPTION.0
}

/// Without the invisible borders Windows adds around a frame.
pub(crate) fn area_of(window: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: `rect` is the RECT both calls fill in.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
        .or_else(|_| GetWindowRect(window, &mut rect))
        .ok()?;
    }
    Some(rect_of(rect)).filter(|r| !r.is_empty())
}

/// Top-level windows that can be seen, front to back.
pub(crate) fn on_screen() -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector passed to EnumWindows just below.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call, while `all` is alive.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all.retain(|&window| is_on_screen(window));
    all
}

/// The windows to read, the one in use first. `opened` are the ones that the
/// last click opened.
pub(crate) fn visible(scope: Scope, opened: &[HWND]) -> Vec<Visible> {
    // SAFETY: no arguments.
    let front = unsafe { GetForegroundWindow() };
    let owner = process_of(front);
    let mut in_front: Vec<Rect> = Vec::new();
    let mut result = Vec::new();
    for window in on_screen() {
        let Some(area) = area_of(window) else { continue };
        // Menus and pop-ups are windows of their own, in front of their app.
        let wanted = match scope {
            Scope::Everything => true,
            Scope::ActiveWindow => window == front || process_of(window) == owner,
            Scope::Opened => opened.contains(&window),
        };
        if wanted && !in_front.iter().any(|w| w.encloses(&area)) {
            result.push(Visible {
                window,
                area,
                in_front: in_front.clone(),
            });
        }
        if scope == Scope::ActiveWindow && window == front {
            break;
        }
        in_front.push(area);
    }
    // The one in use gets the shortest labels.
    result.sort_by_key(|v| v.window != front);
    result
}

/// True when the window belongs to a program with more rights than ours: it
/// would ignore our clicks without a word.
pub(crate) fn is_above_us(window: HWND) -> bool {
    let rights = |answer: windows::core::Result<bool>| match answer {
        Ok(true) => Rights::Administrator,
        Ok(false) => Rights::Usual,
        Err(why) if why.code() == E_ACCESSDENIED => Rights::Secret,
        Err(_) => Rights::Nobody,
    };
    // SAFETY: the pseudo handle needs no closing, and the other one is closed
    // right after.
    unsafe {
        let ours = rights(is_elevated(GetCurrentProcess()));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_of(window));
        let theirs = process.and_then(|process| {
            let elevated = is_elevated(process);
            let _ = CloseHandle(process);
            elevated
        });
        rights(theirs).are_above(ours)
    }
}

/// # Safety
/// `process` must be a valid process handle.
unsafe fn is_elevated(process: HANDLE) -> windows::core::Result<bool> {
    let mut token = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut length = 0;
    // SAFETY: the token is closed here and `elevation` has the size we say.
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
        let answer = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        let _ = CloseHandle(token);
        answer?;
    }
    Ok(elevation.TokenIsElevated != 0)
}
