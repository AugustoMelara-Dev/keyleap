//! The window around the controls: its size, its colours and its messages.

use std::cell::{Cell, RefCell};

use tagleap_core::paint::{DARK, Mark};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, HSTRING, PCWSTR, Result, w};

use super::{Pressed, Role, Window, Wish, controls, surface};
use crate::tray;
use crate::windows_list::LESSON;

thread_local! {
    static APP: RefCell<Option<Box<dyn Window>>> = const { RefCell::new(None) };
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static SCALE: Cell<i32> = const { Cell::new(100) };
    /// Where the focus was when another window came to the front.
    static FOCUS: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

const CLASS: PCWSTR = w!("TagLeapSettings");
const REFRESH: u32 = WM_APP + 1;
const TIMER: usize = 1;
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

pub(super) fn with(act: impl FnOnce(&dyn Window, i32)) {
    APP.with(|app| {
        if let Ok(app) = app.try_borrow()
            && let Some(app) = app.as_deref()
        {
            act(app, SCALE.get());
        }
    });
}

/// Tells the app something and shows what changed.
fn tell(act: impl FnOnce(&mut dyn Window)) {
    let wishes = APP.with(|app| {
        let mut app = app.try_borrow_mut().ok()?;
        let app = app.as_deref_mut()?;
        act(app);
        Some(app.wishes())
    });
    let window = WINDOW.get();
    let Some(wishes) = wishes else { return };
    refresh();
    for wish in wishes {
        // SAFETY: windows of this thread; strings outlive the calls.
        unsafe {
            match wish {
                Wish::Close => {
                    let _ = DestroyWindow(window);
                }
                Wish::Focus(id) => {
                    let _ = SetFocus(controls::find(id));
                }
                Wish::Say(text) => {
                    if let Ok(provider) = UiaHostProviderFromHwnd(window) {
                        let _ = UiaRaiseNotificationEvent(
                            &provider,
                            NotificationKind_ActionCompleted,
                            NotificationProcessing_MostRecent,
                            &BSTR::from(text),
                            &BSTR::from("state"),
                        );
                    }
                }
            }
        }
    }
}

fn refresh() {
    let window = WINDOW.get();
    let (mut wanted, mut wait, mut title) = (Vec::new(), None, String::new());
    with(|app, scale| {
        wanted = app.controls(scale);
        wait = app.wait();
        title = app.title();
    });
    let done = controls::apply(window, wanted);
    // SAFETY: a window of this thread; the string outlives the call.
    unsafe {
        if !done {
            let _ = PostMessageW(Some(window), REFRESH, WPARAM(0), LPARAM(0));
            return;
        }
        let _ = SetWindowTextW(window, &HSTRING::from(title));
        let _ = InvalidateRect(Some(window), None, false);
        match wait {
            Some(wait) => {
                SetTimer(Some(window), TIMER, wait, None);
            }
            None => {
                let _ = KillTimer(Some(window), TIMER);
            }
        }
    }
}

/// Dark or light, and on Windows 11 the same colour as the window. Older
/// versions refuse what they do not know, and that is fine.
fn color_title_bar(window: HWND) {
    with(|app, _| {
        let bar = app.title_bar();
        let dark = BOOL::from(bar.dark);
        let color = bar.color.map_or(DWMWA_COLOR_DEFAULT, |c| {
            (c.0 & 0xFF) << 16 | c.0 & 0xFF00 | c.0 >> 16
        });
        // SAFETY: each value is four bytes, as we say, and outlives its call.
        unsafe {
            let _ = DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
            let _ = DwmSetWindowAttribute(window, DWMWA_CAPTION_COLOR, (&raw const color).cast(), 4);
        }
    });
}

/// What the title bar has besides the button that closes.
fn styles() -> (WINDOW_STYLE, WINDOW_EX_STYLE) {
    let mut bare = false;
    with(|app, _| bare = app.title_bar().bare);
    match bare {
        true => (STYLE & !WS_MINIMIZEBOX, WS_EX_DLGMODALFRAME),
        false => (STYLE, WINDOW_EX_STYLE(0)),
    }
}

/// Takes the size the monitor asks for, or the largest that fits: nothing ever
/// ends up below the edge of the screen. `corner` keeps the window there;
/// without it, it goes to the middle.
fn resize(window: HWND, corner: Option<(i32, i32)>) {
    let mut size = (0, 0);
    with(|app, _| size = app.size());
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut frame = RECT::default();
    // SAFETY: a window of this thread; the structures outlive the calls.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor);
        let dpi = GetDpiForWindow(window).max(96);
        let (style, more) = styles();
        let _ = AdjustWindowRectExForDpi(&mut frame, style, false, more, dpi);
        let (extra_w, extra_h) = (frame.right - frame.left, frame.bottom - frame.top);
        let work = monitor.rcWork;
        let (room_w, room_h) = (work.right - work.left, work.bottom - work.top);
        let scale = (dpi as i32 * 100 / 96)
            .min((room_w - extra_w) * 100 / size.0)
            .min((room_h - extra_h) * 100 / size.1)
            .max(50);
        SCALE.set(scale);
        let (width, height) = (size.0 * scale / 100 + extra_w, size.1 * scale / 100 + extra_h);
        let middle = (work.left + (room_w - width) / 2, work.top + (room_h - height) / 2);
        let (x, y) = corner.unwrap_or(middle);
        let _ = SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        // The large one is what the taskbar shows.
        let icons = [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)];
        let icons = &icons[..if more.0 == 0 { 2 } else { 1 }];
        for &(icon, metric) in icons {
            if let Some(image) = tray::image(GetSystemMetricsForDpi(metric, dpi).max(16), Mark::On, &DARK) {
                let (which, image) = (WPARAM(icon as usize), LPARAM(image.0 as isize));
                let old = SendMessageW(window, WM_SETICON, Some(which), Some(image));
                let _ = DestroyIcon(HICON(old.0 as _));
            }
        }
    }
}

/// Shows the window that is already open, if there is one. Remembers that this
/// process is the first otherwise.
pub fn bring_to_front() -> bool {
    // SAFETY: static names. The handle is left open on purpose.
    unsafe {
        let first = CreateMutexW(None, false, w!("Local\\TagLeapSettings"));
        if first.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        if let Ok(window) = FindWindowW(CLASS, PCWSTR::null()) {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
        true
    }
}

/// Opens the window and stays until it closes.
pub fn run(app: Box<dyn Window>) -> Result<()> {
    // SAFETY: the class and its procedure are static, every window belongs to
    // this thread, and `message` outlives each call.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&class);
        // On the monitor where the person is.
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        APP.set(Some(app));
        let (style, more) = styles();
        let window = CreateWindowExW(
            more,
            CLASS,
            PCWSTR::null(),
            style,
            mouse.x,
            mouse.y,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?;
        WINDOW.set(window);
        if more.0 != 0 {
            // The resident draws its labels larger over this one.
            let _ = SetPropW(window, LESSON, Some(HANDLE(1 as _)));
        }
        resize(window, None);
        color_title_bar(window);
        tell(|_| {});
        // Whoever opened this with the keyboard sees the focus right away.
        SendMessageW(
            window,
            WM_CHANGEUISTATE,
            Some(WPARAM(UIS_INITIALIZE as usize)),
            None,
        );
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !takes(&message) && !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    APP.take();
    Ok(())
}

/// While the app listens for a shortcut no key does anything else. The arrows
/// go up and down where there are rows.
fn takes(message: &MSG) -> bool {
    let mut wanted = false;
    with(|app, _| wanted = app.wants_keys());
    let arrow = message.message == WM_KEYDOWN && [VK_UP.0, VK_DOWN.0].contains(&(message.wParam.0 as u16));
    if !wanted && arrow {
        return controls::change_row(message.wParam.0 as u16 == VK_DOWN.0);
    }
    if !wanted || !(WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
        return false;
    }
    if matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        // SAFETY: plain values.
        let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
        let pressed = Pressed {
            key: message.wParam.0 as u32,
            ctrl: held(VK_CONTROL),
            alt: held(VK_MENU),
            shift: held(VK_SHIFT),
            win: held(VK_LWIN) || held(VK_RWIN),
        };
        tell(|app| app.key(pressed));
    }
    true
}

/// Enter presses the button that has the focus.
fn press_focused() {
    // SAFETY: windows of this thread and plain values.
    unsafe {
        let focus = GetFocus();
        let id = GetDlgCtrlID(focus) as u16;
        let mut button = false;
        with(|app, scale| {
            let mut all = app.controls(scale).into_iter();
            button = all.any(|c| c.id == id && c.role == Role::Button);
        });
        if button {
            tell(|app| app.clicked(id, true));
        }
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let id = wparam.0 as u16;
    match message {
        WM_PAINT => surface::paint(window, |canvas| with(|app, scale| app.draw(canvas, scale))),
        WM_ERASEBKGND => return LRESULT(1),
        WM_COMMAND if id == IDOK.0 as u16 => press_focused(),
        WM_COMMAND if id == IDCANCEL.0 as u16 => tell(|app| app.escape()),
        WM_COMMAND if wparam.0 >> 16 == BN_CLICKED as usize => {
            let by_hand = controls::was_by_hand();
            tell(|app| app.clicked(id, by_hand));
        }
        WM_ACTIVATE => {
            let active = id != WA_INACTIVE as u16;
            // SAFETY: plain call.
            let focus = unsafe { GetFocus() };
            if !active && !focus.is_invalid() {
                FOCUS.set(focus);
            }
            tell(|app| app.activated(active));
            if active {
                focus_again();
            }
        }
        WM_SETFOCUS => focus_again(),
        WM_TIMER => tell(|app| app.tick()),
        REFRESH => refresh(),
        WM_DPICHANGED => {
            // SAFETY: Windows sends a rectangle that lives during the message.
            let place = unsafe { &*(lparam.0 as *const RECT) };
            resize(window, Some((place.left, place.top)));
            refresh();
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
            tell(|app| app.look_changed());
            color_title_bar(window);
        }
        // SAFETY: plain call.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: forwards the untouched arguments.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn focus_again() {
    // SAFETY: a window that is gone only makes the check fail.
    unsafe {
        let last = FOCUS.get();
        let still = IsWindow(Some(last)).as_bool() && IsChild(WINDOW.get(), last).as_bool();
        let _ = SetFocus(if still { Some(last) } else { controls::first_stop() });
    }
}
