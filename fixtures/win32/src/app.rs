use std::cell::Cell;
use std::time::Duration;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{COLOR_BTNFACE, GetSysColorBrush};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

pub const BUTTONS: i32 = 60;
const EDIT: i32 = 900;
/// Stops answering for `wparam` milliseconds.
const HANG: u32 = WM_APP + 1;
/// Removes button `wparam`.
const REMOVE: u32 = WM_APP + 2;
/// Moves the buttons one place, as a list that just got a new row.
const SHUFFLE: u32 = WM_APP + 3;
/// Gives button `wparam` another name in the same place, as a list does when
/// it uses the same row for another thing.
const RENAME: u32 = WM_APP + 4;
/// Puts a new button in the place of `wparam`, with the same name.
const REPLACE: u32 = WM_APP + 5;

thread_local!(static CLICKS: Cell<u32> = const { Cell::new(0) });

fn say(button: HWND, kind: &str) {
    CLICKS.set(CLICKS.get() + 1);
    // SAFETY: handles of this process; the string outlives the call.
    unsafe {
        let id = GetDlgCtrlID(button);
        let text = HSTRING::from(format!("{} {kind} {id}", CLICKS.get()));
        if let Ok(parent) = GetParent(button) {
            let _ = SetWindowTextW(parent, &text);
        }
    }
}

unsafe extern "system" fn on_button(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_LBUTTONDOWN => say(window, "left"),
        WM_LBUTTONDBLCLK => say(window, "double"),
        WM_RBUTTONDOWN => say(window, "right"),
        WM_MBUTTONDOWN => say(window, "middle"),
        _ => {}
    }
    // SAFETY: forwards the untouched arguments.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn place_of(i: i32) -> (i32, i32) {
    (20 + (i % 6) * 150, 60 + (i / 6) * 44)
}

unsafe extern "system" fn on_window(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        HANG => std::thread::sleep(Duration::from_millis(wparam.0 as u64)),
        // SAFETY: handles of this process.
        REMOVE => unsafe {
            if let Ok(button) = GetDlgItem(Some(window), wparam.0 as i32) {
                let _ = DestroyWindow(button);
            }
        },
        // SAFETY: handles of this process and a static string.
        RENAME => unsafe {
            if let Ok(button) = GetDlgItem(Some(window), wparam.0 as i32) {
                let _ = SetWindowTextW(button, w!("Delete everything"));
            }
        },
        REPLACE => replace(window, wparam.0 as i32),
        SHUFFLE => {
            for i in 0..BUTTONS {
                let (x, y) = place_of((i + 1) % BUTTONS);
                // SAFETY: handles of this process.
                unsafe {
                    if let Ok(button) = GetDlgItem(Some(window), i + 1) {
                        let _ = SetWindowPos(button, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
                    }
                }
            }
        }
        // SAFETY: plain call.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: forwards the untouched arguments.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn replace(window: HWND, id: i32) {
    let (x, y) = place_of(id - 1);
    let text = HSTRING::from(format!("Button {id}"));
    // SAFETY: handles of this process, and the text outlives the calls.
    unsafe {
        if let Ok(old) = GetDlgItem(Some(window), id) {
            let _ = DestroyWindow(old);
        }
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP;
        let place = Some(HMENU(id as isize as _));
        let new = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &text,
            style,
            x,
            y,
            130,
            32,
            Some(window),
            place,
            None,
            None,
        );
        if let Ok(new) = new {
            let _ = SetWindowSubclass(new, Some(on_button), 1, 0);
        }
    }
}

pub fn run() -> Result<()> {
    // SAFETY: the class and strings are static, and every window belongs to
    // this thread; `message` outlives each call.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_window),
            hInstance: instance,
            lpszClassName: w!("KeyleapFixture"),
            hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("KeyleapFixture"),
            w!("0 none 0"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            200,
            120,
            960,
            560,
            None,
            None,
            Some(instance),
            None,
        )?;
        let child = |class: PCWSTR, text: &HSTRING, style: u32, (x, y): (i32, i32), (w, h), id: i32| {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                text,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
                x,
                y,
                w,
                h,
                Some(window),
                Some(HMENU(id as isize as _)),
                Some(instance),
                None,
            )
        };
        let edit = child(
            w!("EDIT"),
            &HSTRING::new(),
            WS_BORDER.0 | ES_AUTOHSCROLL as u32,
            (20, 16),
            (890, 26),
            EDIT,
        )?;
        for i in 0..BUTTONS {
            let text = HSTRING::from(format!("Button {}", i + 1));
            let button = child(w!("BUTTON"), &text, 0, place_of(i), (130, 32), i + 1)?;
            let _ = SetWindowSubclass(button, Some(on_button), 1, 0);
        }
        let _ = SetForegroundWindow(window);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(edit));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
