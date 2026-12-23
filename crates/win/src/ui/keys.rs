//! What the keyboard of this person looks like.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The sign on a key, for keys that change with the layout.
pub fn key_sign(key: u32) -> Option<char> {
    // SAFETY: plain values.
    let sign = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) };
    // The top bit marks an accent that waits for its letter.
    char::from_u32(sign & 0x7FFF_FFFF).filter(|c| !c.is_control())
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
