//! From our canvas to a window, and to its icon.

use keyleap_core::raster::Canvas;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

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
