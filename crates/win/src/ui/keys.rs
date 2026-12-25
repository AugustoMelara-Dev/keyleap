//! What the keyboard of this person looks like.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The sign on a key, for keys that change with the layout.
pub fn key_sign(key: u32) -> Option<char> {
    // SAFETY: plain values.
    let sign = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) };
    // The top bit marks an accent that waits for its letter.
    char::from_u32(sign & 0x7FFF_FFFF).filter(|c| !c.is_control())
}

/// Whether AltGr, with or without Shift, types something with this key. An
/// accent that waits for its letter counts.
pub fn types_with_alt_gr(key: u32, shift: bool) -> bool {
    let mut state = [0u8; 256];
    for (code, on) in [(VK_CONTROL, true), (VK_MENU, true), (VK_SHIFT, shift)] {
        state[code.0 as usize] = if on { 0x80 } else { 0 };
    }
    let mut text = [0u16; 8];
    /// Leaves accents waiting to be combined as they were.
    const KEEP_STATE: u32 = 1 << 2;
    // SAFETY: both arrays outlive the call and carry their length.
    let length = unsafe {
        let scan = MapVirtualKeyW(key, MAPVK_VK_TO_VSC);
        ToUnicodeEx(
            key,
            scan,
            &state,
            &mut text,
            KEEP_STATE,
            Some(GetKeyboardLayout(0)),
        )
    };
    length < 0 || (length > 0 && text[0] >= u16::from(b' '))
}

/// The three rows of letters, as they are on this keyboard.
pub fn letter_rows() -> [String; 3] {
    let row = |keys: std::ops::RangeInclusive<u32>| {
        // SAFETY: plain values.
        keys.map(|key| unsafe { MapVirtualKeyW(key, MAPVK_VSC_TO_VK) })
            .filter_map(char::from_u32)
            .filter(char::is_ascii_uppercase)
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    let rows: [String; 3] = [row(0x10..=0x19), row(0x1E..=0x27), row(0x2C..=0x35)];
    if rows.iter().map(String::len).sum::<usize>() == 26 {
        rows
    } else {
        ["qwertyuiop", "asdfghjkl", "zxcvbnm"].map(str::to_owned)
    }
}
