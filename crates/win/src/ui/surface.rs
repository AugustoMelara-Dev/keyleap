//! From our canvas to a window, and to its icon.

use keyleap_core::paint::{DARK, Mark, icon};
use keyleap_core::raster::Canvas;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Answers `WM_PAINT` with what `draw` leaves on the canvas.
pub(super) fn paint(window: HWND, draw: impl FnOnce(&mut Canvas<'_>)) {
    let mut area = RECT::default();
    // SAFETY: `area` outlives the call.
    let _ = unsafe { GetClientRect(window, &mut area) };
    let (width, height) = (area.right.max(1), area.bottom.max(1));
    let mut pixels = vec![0u32; (width * height) as usize];
    draw(&mut Canvas {
        width,
        height,
        pixels: &mut pixels,
    });
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: `pixels` holds the width * height pixels that `info` describes,
    // and every structure outlives the calls. Begin and End go in pairs.
    unsafe {
        let screen = BeginPaint(window, &mut paint);
        SetDIBitsToDevice(
            screen,
            0,
            0,
            width as u32,
            height as u32,
            0,
            0,
            0,
            height as u32,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
        let _ = EndPaint(window, &paint);
    }
}

/// The label with the K, for the title bar and the taskbar.
pub(super) fn app_icon(size: i32) -> Option<HICON> {
    let mut pixels = vec![0u32; (size * size) as usize];
    let mut canvas = Canvas {
        width: size,
        height: size,
        pixels: &mut pixels,
    };
    icon(&mut canvas, size, Mark::On, &DARK);
    // Icons want colours that were not multiplied by their transparency.
    for pixel in &mut pixels {
        let alpha = *pixel >> 24;
        if alpha != 0 {
            let full = |shift: u32| ((*pixel >> shift & 255) * 255 / alpha).min(255) << shift;
            *pixel = alpha << 24 | full(16) | full(8) | full(0);
        }
    }
    let mask = vec![0u8; (size * size) as usize];
    // SAFETY: both bitmaps copy at most `size * size` pixels from live
    // vectors, and the icon makes its own copies, so they can go.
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
