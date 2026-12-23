//! The icon next to the clock, and its menu.

use keyleap_core::paint::{Mark, Palette, icon};
use keyleap_core::raster::Canvas;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

use crate::host::TRAY;

pub(crate) struct Tray {
    window: HWND,
    shown: Option<HICON>,
}

impl Tray {
    pub fn new(window: HWND) -> Self {
        Tray { window, shown: None }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        }
    }

    pub fn show(&mut self, mark: Mark, palette: &Palette, tip: &str) {
        // SAFETY: a plain question.
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let Some(image) = image(size, mark, palette) else {
            return;
        };
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = TRAY;
        data.hIcon = image;
        let room = data.szTip.len() - 1;
        for (place, unit) in data.szTip.iter_mut().zip(tip.encode_utf16().take(room)) {
            *place = unit;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: `data` carries its size and outlives each call; the previous
        // image is destroyed once nobody shows it.
        unsafe {
            // Adding fails when it is there, changing when it is not. After
            // Explorer restarts it is not, whatever we remember.
            if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                let _ = Shell_NotifyIconW(NIM_ADD, &data);
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
            if let Some(old) = self.shown.replace(image) {
                let _ = DestroyIcon(old);
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            if let Some(image) = self.shown.take() {
                let _ = DestroyIcon(image);
            }
        }
    }
}

pub(crate) fn image(size: i32, mark: Mark, palette: &Palette) -> Option<HICON> {
    let mut pixels = vec![0u32; (size * size) as usize];
    let mut canvas = Canvas {
        width: size,
        height: size,
        pixels: &mut pixels,
    };
    icon(&mut canvas, size, mark, palette);
    // Icons want colours that were not multiplied by their transparency.
    for pixel in &mut pixels {
        let alpha = *pixel >> 24;
        if alpha != 0 {
            let full = |shift: u32| (((*pixel >> shift & 255) * 255 / alpha).min(255)) << shift;
            *pixel = alpha << 24 | full(16) | full(8) | full(0);
        }
    }
    let mask = vec![0u8; (size * size) as usize];
    // SAFETY: both bitmaps copy `size * size` pixels from live vectors, and
    // the icon makes its own copies, so they can go.
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast()));
        let mask = CreateBitmap(size, size, 1, 1, Some(mask.as_ptr().cast()));
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let image = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        image
    }
}

/// Shows a menu and waits. Returns the position of what was chosen.
pub(crate) fn choose(window: HWND, items: &[&str]) -> Option<usize> {
    let mut at = POINT::default();
    // SAFETY: strings outlive the calls and the menu is destroyed here.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, item) in items.iter().enumerate() {
            let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(*item));
        }
        let _ = GetCursorPos(&mut at);
        // Without this the menu stays when the person clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, None, window, None);
        let _ = DestroyMenu(menu);
        (chosen.0 as usize).checked_sub(1)
    }
}
