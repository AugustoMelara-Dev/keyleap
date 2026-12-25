//! Keeps the real controls equal to the list the app wants.

use std::cell::{Cell, RefCell};

use tagleap_core::geometry::{Rect, next_row};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_HARDWARE, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

use super::{Control, Role, Touch, frame, surface};

thread_local! {
    static SHOWN: RefCell<Vec<(Control, HWND)>> = const { RefCell::new(Vec::new()) };
    /// Changing a control can bring us back here. The second time waits.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static HOVERED: Cell<isize> = const { Cell::new(0) };
    static POINTER: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static BY_HAND: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn find(id: u16) -> Option<HWND> {
    SHOWN.with_borrow(|shown| shown.iter().find(|(c, _)| c.id == id).map(|&(_, w)| w))
}

/// Up and down among boxes laid out in rows. Windows only knows next and
/// previous. False when there is nothing there.
pub(super) fn change_row(down: bool) -> bool {
    // SAFETY: no arguments.
    let focus = unsafe { GetFocus() };
    let target = SHOWN.with_borrow(|shown| {
        let from = shown.iter().position(|&(_, window)| window == focus)?;
        let first = shown[..=from].iter().rposition(|(c, _)| c.first)?;
        let rest = shown[first + 1..].iter().position(|(c, _)| c.first);
        let group = &shown[first..rest.map_or(shown.len(), |end| first + 1 + end)];
        if group.iter().any(|(c, _)| c.role != Role::Check) {
            return None;
        }
        let places: Vec<Rect> = group.iter().map(|(c, _)| c.place).collect();
        next_row(&places, from - first, down).map(|index| group[index].1)
    });
    // SAFETY: a window of this thread.
    target.is_some_and(|window| unsafe { SetFocus(Some(window)) }.is_ok())
}

/// Whether the last click came from a mouse or a key of this computer.
pub(super) fn was_by_hand() -> bool {
    BY_HAND.take()
}

/// False when it has to be tried again later.
pub(super) fn apply(parent: HWND, wanted: Vec<Control>) -> bool {
    if BUSY.replace(true) {
        return false;
    }
    let mut old = SHOWN.take();
    let same_order = old.iter().map(|(c, _)| c.id).eq(wanted.iter().map(|c| c.id));
    let mut now = Vec::with_capacity(wanted.len());
    for control in wanted {
        let known = old
            .iter()
            .position(|(c, _)| c.id == control.id && c.role == control.role);
        if let Some(at) = known {
            let (before, window) = old.swap_remove(at);
            change(window, &before, &control);
            now.push((control, window));
        } else if let Some(window) = create(parent, &control) {
            now.push((control, window));
        }
    }
    // SAFETY: windows of this thread; the calls take plain values.
    unsafe {
        let focus = GetFocus();
        if !same_order {
            // Tab follows this order.
            for pair in now.windows(2) {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                let _ = SetWindowPos(pair[1].1, Some(pair[0].1), 0, 0, 0, 0, flags);
            }
        }
        // The focus never gets lost with a control that goes away.
        let lost = old.iter().any(|&(_, window)| window == focus);
        let off = now.iter().any(|(c, window)| *window == focus && !c.enabled);
        if (lost || off)
            && let Some((_, window)) = now.iter().find(|(c, _)| c.enabled && c.stop)
        {
            let _ = SetFocus(Some(*window));
        }
        for (_, window) in old {
            let _ = DestroyWindow(window);
        }
        for &(_, window) in &now {
            let _ = InvalidateRect(Some(window), None, false);
        }
    }
    SHOWN.set(now);
    BUSY.set(false);
    true
}

pub(super) fn first_stop() -> Option<HWND> {
    SHOWN.with_borrow(|shown| shown.iter().find(|(c, _)| c.stop && c.enabled).map(|&(_, w)| w))
}

fn change(window: HWND, before: &Control, now: &Control) {
    // SAFETY: a window of this thread; the string outlives the call.
    unsafe {
        if before.place != now.place {
            let p = now.place;
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, None, p.left, p.top, p.width(), p.height(), flags);
        }
        if before.name != now.name {
            let _ = SetWindowTextW(window, &HSTRING::from(&now.name));
        }
        if before.enabled != now.enabled {
            let _ = EnableWindow(window, now.enabled);
        }
        set_check(window, now);
    }
}

/// Windows changes the mark by itself on a click: always say what it should be.
fn set_check(window: HWND, control: &Control) {
    if matches!(control.role, Role::Check | Role::Radio) {
        let mark = WPARAM(control.checked.into());
        // SAFETY: a window of this thread and plain values.
        unsafe {
            if SendMessageW(window, BM_GETCHECK, None, None).0 as usize != mark.0 {
                SendMessageW(window, BM_SETCHECK, Some(mark), None);
            }
        }
    }
}

fn create(parent: HWND, control: &Control) -> Option<HWND> {
    let (class, kind) = match control.role {
        Role::Button => (w!("BUTTON"), BS_PUSHBUTTON as u32),
        Role::Check => (w!("BUTTON"), BS_AUTOCHECKBOX as u32),
        Role::Radio => (w!("BUTTON"), BS_AUTORADIOBUTTON as u32),
        // SS_NOPREFIX: its text is not a name with a mnemonic.
        Role::Text => (w!("STATIC"), 0x80),
    };
    let mut style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WINDOW_STYLE(kind);
    if control.first {
        style |= WS_GROUP;
    }
    if control.stop {
        style |= WS_TABSTOP;
    }
    if !control.enabled {
        style |= WS_DISABLED;
    }
    let p = control.place;
    // SAFETY: static class names, a string that outlives the call, and a
    // procedure that is removed with its window.
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(&control.name),
            style,
            p.left,
            p.top,
            p.width(),
            p.height(),
            Some(parent),
            Some(HMENU(usize::from(control.id) as _)),
            GetModuleHandleW(None).ok().map(|module| HINSTANCE(module.0)),
            None,
        )
        .ok()?;
        let _ = SetWindowSubclass(window, Some(on_control), 1, 0);
        set_check(window, control);
        Some(window)
    }
}

/// How the control is right now.
fn touch(window: HWND) -> Touch {
    // SAFETY: a window of this thread and plain values.
    unsafe {
        // The window knows it for all of them, also for the ones just created.
        let parent = GetParent(window).unwrap_or(window);
        let hidden = SendMessageW(parent, WM_QUERYUISTATE, None, None).0 as u32;
        let state = SendMessageW(window, BM_GETSTATE, None, None).0 as u32;
        Touch {
            focus: GetFocus() == window && hidden & UISF_HIDEFOCUS == 0,
            hover: HOVERED.get() == window.0 as isize,
            pressed: state & BST_PUSHED != 0,
            mnemonics: hidden & UISF_HIDEACCEL == 0,
        }
    }
}

/// Windows also says that the mouse moved when a window opens under it.
fn has_moved() -> bool {
    let mut now = POINT::default();
    // SAFETY: the structure outlives the call.
    let known = unsafe { GetCursorPos(&mut now) }.is_ok();
    let before = POINTER.replace(Some((now.x, now.y)));
    known && before.is_some_and(|before| before != (now.x, now.y))
}

fn hover(window: HWND, on: bool) {
    if (HOVERED.get() == window.0 as isize) == on {
        return;
    }
    HOVERED.set(if on { window.0 as isize } else { 0 });
    // SAFETY: a window of this thread; the structure carries its size.
    unsafe {
        if on {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
        }
        let _ = InvalidateRect(Some(window), None, false);
    }
}

fn from_this_computer() -> bool {
    let mut source = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: the structure outlives the call.
    unsafe { GetCurrentInputMessageSource(&mut source) }.is_ok() && source.originId == IMO_HARDWARE
}

unsafe extern "system" fn on_control(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_PAINT => {
            // SAFETY: a window of this thread.
            let id = unsafe { GetDlgCtrlID(window) } as u16;
            let touch = touch(window);
            surface::paint(window, |canvas| {
                frame::with(|app, scale| app.draw_control(canvas, id, touch, scale));
            });
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        // Windows would draw its own button for these without asking.
        BM_SETSTATE | BM_SETCHECK | BM_SETSTYLE | WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_SETTEXT
        | WM_UPDATEUISTATE => {
            // SAFETY: forwards the untouched arguments to a window that is
            // visible before and after.
            unsafe {
                DefWindowProcW(window, WM_SETREDRAW, WPARAM(0), LPARAM(0));
                let result = DefSubclassProc(window, message, wparam, lparam);
                DefWindowProcW(window, WM_SETREDRAW, WPARAM(1), LPARAM(0));
                let _ = InvalidateRect(Some(window), None, false);
                return result;
            }
        }
        WM_MOUSEMOVE => hover(window, HOVERED.get() != 0 || has_moved()),
        WM_MOUSELEAVE => hover(window, false),
        WM_LBUTTONUP | WM_KEYUP => BY_HAND.set(from_this_computer()),
        _ => {}
    }
    // SAFETY: forwards the untouched arguments.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
