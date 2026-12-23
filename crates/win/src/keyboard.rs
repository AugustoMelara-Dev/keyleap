//! The keyboard: system shortcuts at rest, and a hook only while labels show.

use keyleap_core::config::Shortcut;
use keyleap_core::keys::{Code, Meaning, Modifier, Modifiers};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::host;
use crate::mouse::OURS;

/// The hook exists while this value does.
pub(crate) struct Hook(HHOOK);

impl Hook {
    pub fn install() -> Option<Self> {
        // SAFETY: `on_key` is a static function of this module, and the hook is
        // removed on this same thread when dropped.
        unsafe {
            let module = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0)
                .ok()
                .map(Hook)
        }
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: a handle from `install`, removed once.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION Windows passes a valid KBDLLHOOKSTRUCT.
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let up = key.flags.contains(LLKHF_UP);
        let extended = key.flags.contains(LLKHF_EXTENDED);
        if key.dwExtraInfo != OURS && host::key((key.vkCode, key.scanCode, up, extended)) {
            return LRESULT(1);
        }
    }
    // SAFETY: forwards the untouched arguments.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Every key held right now. Codes 1 to 6 are mouse buttons, and the generic
/// Shift, Ctrl and Alt repeat what their left and right versions say.
pub(crate) fn held_keys() -> Vec<u32> {
    (0x08..=0xFE)
        .filter(|code| !(0x10..=0x12).contains(code))
        // SAFETY: plain values.
        .filter(|&code| unsafe { GetAsyncKeyState(code) } < 0)
        .map(|code| code as u32)
        .collect()
}

pub(crate) fn meaning(key: u32, scan: u32, modifiers: Modifiers) -> Meaning {
    let code = match VIRTUAL_KEY(key as u16) {
        VK_LSHIFT | VK_RSHIFT | VK_SHIFT => return Meaning::Modifier(Modifier::Shift),
        VK_LCONTROL | VK_RCONTROL | VK_CONTROL => return Meaning::Modifier(Modifier::Ctrl),
        VK_LMENU | VK_RMENU | VK_MENU => return Meaning::Modifier(Modifier::Alt),
        VK_ESCAPE => Code::Escape,
        VK_RETURN => Code::Enter,
        VK_BACK => Code::Backspace,
        VK_TAB => Code::Tab,
        VK_SPACE => Code::Space,
        VK_UP => Code::Up,
        VK_DOWN => Code::Down,
        VK_LEFT => Code::Left,
        VK_RIGHT => Code::Right,
        VK_PRIOR => Code::PageUp,
        VK_NEXT => Code::PageDown,
        VK_HOME => Code::Home,
        VK_END => Code::End,
        _ => Code::Other,
    };
    let text = character(key, scan, modifiers);
    let letter = character(key, scan, Modifiers::default()).map(|c| c.to_ascii_lowercase());
    match letter {
        Some(letter) if code == Code::Other && letter.is_ascii_lowercase() => Meaning::Key {
            code: Code::Letter(letter),
            text,
        },
        // Layouts without Latin letters: the key code still names one.
        _ if code == Code::Other && (0x41..=0x5A).contains(&key) => Meaning::Key {
            code: Code::Letter((key as u8).to_ascii_lowercase() as char),
            text,
        },
        _ => Meaning::Key { code, text },
    }
}

/// What the layout of the app in front types with this key.
fn character(key: u32, scan: u32, modifiers: Modifiers) -> Option<char> {
    const DOWN: u8 = 0x80;
    /// Leaves accents waiting to be combined as they were.
    const KEEP_STATE: u32 = 1 << 2;
    let mut state = [0u8; 256];
    let mut set = |code: VIRTUAL_KEY, on: bool| state[code.0 as usize] = if on { DOWN } else { 0 };
    set(VK_SHIFT, modifiers.shift);
    // AltGr arrives as Ctrl plus Alt. Either one alone types nothing.
    let alt_gr = modifiers.ctrl && modifiers.alt;
    set(VK_CONTROL, alt_gr);
    set(VK_MENU, alt_gr);
    let mut text = [0u16; 8];
    // SAFETY: both arrays outlive the call and carry their length.
    let length = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let layout = GetKeyboardLayout(thread);
        ToUnicodeEx(key, scan, &state, &mut text, KEEP_STATE, Some(layout))
    };
    char::decode_utf16(text.iter().copied().take(length.max(0) as usize))
        .next()?
        .ok()
        .filter(|c| !c.is_control())
}

pub(crate) const ESCAPE_ID: i32 = 100;

fn flags(shortcut: &Shortcut) -> HOT_KEY_MODIFIERS {
    let each = [
        (shortcut.ctrl, MOD_CONTROL),
        (shortcut.alt, MOD_ALT),
        (shortcut.shift, MOD_SHIFT),
        (shortcut.win, MOD_WIN),
    ];
    let on = each.into_iter().filter(|(on, _)| *on);
    on.fold(HOT_KEY_MODIFIERS(0), |all, (_, flag)| all | flag)
}

/// False when another program already has it.
pub(crate) fn register(window: HWND, id: i32, shortcut: &Shortcut) -> bool {
    let modifiers = flags(shortcut) | MOD_NOREPEAT;
    // SAFETY: a window of this thread and plain values.
    unsafe { RegisterHotKey(Some(window), id, modifiers, shortcut.key) }.is_ok()
}

/// `Esc` with whatever part of a shortcut is still held.
pub(crate) fn watch_escape(window: HWND, on: bool, shortcuts: &[Shortcut]) {
    // Every set of modifiers is a number from 0 to 15.
    for held in 0..16 {
        let id = ESCAPE_ID + held as i32;
        let part_of = |s: &Shortcut| held & !flags(s).0 == 0;
        // SAFETY: a window of this thread and plain values.
        unsafe {
            if !on {
                let _ = UnregisterHotKey(Some(window), id);
            } else if held == 0 || shortcuts.iter().any(part_of) {
                let modifiers = HOT_KEY_MODIFIERS(held) | MOD_NOREPEAT;
                let _ = RegisterHotKey(Some(window), id, modifiers, u32::from(VK_ESCAPE.0));
            }
        }
    }
}

pub(crate) fn unregister(window: HWND, id: i32) {
    // SAFETY: a window of this thread.
    let _ = unsafe { UnregisterHotKey(Some(window), id) };
}
