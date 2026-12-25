//! The icon next to the clock, and its menu.

use std::cell::{Cell, RefCell};

use keyleap_core::paint::{Mark, Palette, icon};
use keyleap_core::raster::Canvas;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

use crate::host::{SHOW_TRAY, TRAY};

/// What the icon has to say, as `show_soon` got it.
struct News {
    mark: Mark,
    palette: Palette,
    tip: String,
}

thread_local! {
    static NEWS: RefCell<Option<News>> = const { RefCell::new(None) };
    static SHOWN: Cell<Option<HICON>> = const { Cell::new(None) };
}

/// Windows asks Explorer, which may be busy, and meanwhile hands us messages
/// and keys. So this waits its turn instead of happening in the middle of
/// something else.
pub(crate) fn show_soon(window: HWND, mark: Mark, palette: Palette, tip: String) {
    NEWS.set(Some(News { mark, palette, tip }));
    // SAFETY: a window of this thread.
    let _ = unsafe { PostMessageW(Some(window), SHOW_TRAY, WPARAM(0), LPARAM(0)) };
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

pub(crate) fn show(window: HWND) {
    let Some(News { mark, palette, tip }) = NEWS.take() else {
        return;
    };
    // SAFETY: a plain question.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let Some(image) = image(size, mark, &palette) else {
        return;
    };
    let mut data = data(window);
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
        if let Some(old) = SHOWN.replace(Some(image)) {
            let _ = DestroyIcon(old);
        }
    }
}

pub(crate) fn remove(window: HWND) {
    // SAFETY: as above.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(window));
        if let Some(image) = SHOWN.take() {
            let _ = DestroyIcon(image);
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
        // A row is as tall as its picture. An empty one gives room to the text,
        // and to the labels that go beside it.
        let height = 26 * GetDpiForSystem() as i32 / 96;
        let nothing = vec![0u32; height as usize];
        let nothing = CreateBitmap(1, height, 1, 32, Some(nothing.as_ptr().cast()));
        for (i, item) in items.iter().enumerate() {
            if i > 0 && i + 1 == items.len() {
                // Leaving is not one more of the same.
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(*item));
            let picture = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_BITMAP,
                hbmpItem: nothing,
                ..Default::default()
            };
            let _ = SetMenuItemInfoW(menu, (i + 1) as u32, false, &picture);
        }
        // No room at the left for marks that never come.
        let plain = MENUINFO {
            cbSize: size_of::<MENUINFO>() as u32,
            fMask: MIM_STYLE,
            dwStyle: MNS_NOCHECK,
            ..Default::default()
        };
        let _ = SetMenuInfo(menu, &plain);
        let _ = GetCursorPos(&mut at);
        // The menu goes above the icon, or beside it, never over it.
        let who = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: window,
            uID: 1,
            ..Default::default()
        };
        let place = Shell_NotifyIconGetRect(&who).ok();
        let around = TPMPARAMS {
            cbSize: size_of::<TPMPARAMS>() as u32,
            rcExclude: place.unwrap_or_default(),
        };
        if let Some(place) = place {
            at = POINT {
                x: (place.left + place.right) / 2,
                y: place.top,
            };
        }
        // Without this the menu stays when the person clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let flags =
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_CENTERALIGN | TPM_BOTTOMALIGN | TPM_VERTICAL;
        let around = place.is_some().then_some(&raw const around);
        let chosen = TrackPopupMenuEx(menu, flags.0, at.x, at.y, window, around);
        let _ = DestroyMenu(menu);
        let _ = DeleteObject(nothing.into());
        (chosen.0 as usize).checked_sub(1)
    }
}
