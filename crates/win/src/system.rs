//! What the person already told Windows about language and colours.

use tagleap_core::paint::Palette;
use tagleap_core::raster::Color;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Like `es-HN`.
pub fn language() -> String {
    let mut name = [0u16; 85];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) }.max(1) as usize;
    String::from_utf16_lossy(&name[..length - 1])
}

/// Whether apps are set to dark.
pub fn prefers_dark() -> bool {
    is_dark(w!("AppsUseLightTheme"))
}

pub fn taskbar_is_dark() -> bool {
    is_dark(w!("SystemUsesLightTheme"))
}

fn is_dark(setting: PCWSTR) -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    // SAFETY: static strings, and `light` is the four bytes we say.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            setting,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && light == 0
}

/// The colours of the contrast theme, when there is one.
pub fn high_contrast() -> Option<Palette> {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure carries its size and outlives the call.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    if !contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return None;
    }
    let color = |index| {
        // SAFETY: plain values.
        let bgr = unsafe { GetSysColor(index) };
        Color((bgr & 0xFF) << 16 | (bgr & 0xFF00) | (bgr >> 16) & 0xFF)
    };
    Some(Palette {
        line: color(COLOR_WINDOWTEXT),
        plate: color(COLOR_WINDOW),
        letter: color(COLOR_WINDOWTEXT),
        typed: color(COLOR_GRAYTEXT),
        accent: color(COLOR_HIGHLIGHT),
        on_accent: color(COLOR_HIGHLIGHTTEXT),
        line_width: 2,
    })
}
