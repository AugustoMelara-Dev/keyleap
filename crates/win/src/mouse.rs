//! Simulated input: the click itself, in one piece that nothing can split.

use tagleap_core::geometry::Point;
use tagleap_core::session::{Amount, Click, Direction};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marks our own events so the keyboard hook lets them through.
pub(crate) const OURS: usize = 0x4B4C_5031;
/// A key code no keyboard has. Pressed between Alt or Win and their release so
/// that Windows does not open a menu.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

const MODIFIERS: [VIRTUAL_KEY; 8] = [
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

fn key(code: VIRTUAL_KEY, up: bool) -> INPUT {
    let extended = [VK_RCONTROL, VK_RMENU, VK_LWIN, VK_RWIN].contains(&code);
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: flags,
                dwExtraInfo: OURS,
                ..Default::default()
            },
        },
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                dwExtraInfo: OURS,
                ..Default::default()
            },
        },
    }
}

/// Absolute positions go from 0 to 65535 over the whole desktop. The half pixel
/// keeps the rounding on the pixel we asked for.
fn move_to(point: Point) -> INPUT {
    // SAFETY: plain values.
    let [left, top, width, height] = unsafe {
        [
            SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
            SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN,
        ]
        .map(|metric| i64::from(GetSystemMetrics(metric)))
    };
    let scaled = |value: i32, start: i64, length: i64| {
        (((i64::from(value) - start) * 2 + 1) * 65536 / (length.max(1) * 2)) as i32
    };
    mouse(
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        scaled(point.x, left, width),
        scaled(point.y, top, height),
        0,
    )
}

fn is_down(code: VIRTUAL_KEY) -> bool {
    // SAFETY: plain values.
    unsafe { GetAsyncKeyState(i32::from(code.0)) < 0 }
}

/// Lets go, for the app below, of the modifiers still held from the shortcut:
/// Ctrl plus a click is not a click. They are not pressed again: if the person
/// released them meanwhile, they would stay stuck.
fn release_modifiers() -> Vec<INPUT> {
    let held: Vec<_> = MODIFIERS.into_iter().filter(|&code| is_down(code)).collect();
    let mut events = Vec::new();
    if held
        .iter()
        .any(|code| [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].contains(code))
    {
        events.extend([key(NO_KEY, false), key(NO_KEY, true)]);
    }
    events.extend(held.into_iter().map(|code| key(code, true)));
    events
}

/// With Alt still down it would open the menu of the window.
pub(crate) fn space() -> bool {
    let mut events = release_modifiers();
    events.extend([key(VK_SPACE, false), key(VK_SPACE, true)]);
    send(&events)
}

/// A key that we kept from the app below and turned out to be its own.
pub(crate) fn give_back(code: u32, scan: u32, up: bool, extended: bool) {
    let mut event = key(VIRTUAL_KEY(code as u16), up);
    // SAFETY: `key` builds keyboard events.
    let ki = unsafe { &mut event.Anonymous.ki };
    ki.wScan = scan as u16;
    if extended {
        ki.dwFlags |= KEYEVENTF_EXTENDEDKEY;
    }
    send(&[event]);
}

fn send(events: &[INPUT]) -> bool {
    // SAFETY: the slice is valid and the size is that of one element.
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    sent as usize == events.len()
}

/// The shortcut was Alt plus something Windows did not pass on. Without this,
/// releasing Alt would look like Alt alone and open the menu bar.
pub(crate) fn hide_shortcut_from_menus() {
    if [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].into_iter().any(is_down) {
        send(&[key(NO_KEY, false), key(NO_KEY, true)]);
    }
}

/// False when Windows did not take it.
pub(crate) fn click(point: Point, how: Click) -> bool {
    let (left, right) = (
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
    );
    // Simulated buttons are the physical ones: a left-handed mouse swaps them.
    // SAFETY: plain values.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (main, second) = if swapped { (right, left) } else { (left, right) };
    let (button, times) = match how {
        Click::Left => (main, 1),
        Click::Double => (main, 2),
        Click::Right => (second, 1),
        Click::Middle => ((MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP), 1),
        Click::MoveOnly => (main, 0),
    };
    let mut events = release_modifiers();
    events.push(move_to(point));
    for _ in 0..times {
        events.extend([mouse(button.0, 0, 0, 0), mouse(button.1, 0, 0, 0)]);
    }
    send(&events)
}

const NOTCH: i32 = WHEEL_DELTA as i32;

/// Wheel turns over a panel. They reach whatever is under the pointer.
pub(crate) fn wheel(point: Point, direction: Direction, amount: Amount) -> bool {
    let turns = match amount {
        Amount::Line => 1,
        Amount::HalfPage => 5,
        Amount::ToEnd => 200,
    };
    let (flags, sign) = match direction {
        Direction::Up => (MOUSEEVENTF_WHEEL, 1),
        Direction::Down => (MOUSEEVENTF_WHEEL, -1),
        Direction::Right => (MOUSEEVENTF_HWHEEL, 1),
        Direction::Left => (MOUSEEVENTF_HWHEEL, -1),
    };
    let mut events = release_modifiers();
    events.push(move_to(point));
    events.push(mouse(flags, 0, 0, sign * turns * NOTCH));
    send(&events)
}
