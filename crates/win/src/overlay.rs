//! Labels on screen: click-through windows that never take the focus. They
//! exist only while there is something to show.

use keyleap_core::geometry::Screen;
use keyleap_core::paint::Palette;
use keyleap_core::raster::Canvas;
use keyleap_core::scene::Scene;
use keyleap_core::session::View;
use keyleap_core::words::Tongue;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// How the overlay looks. The app decides it from the settings.
pub struct Look {
    pub screens: Vec<Screen>,
    pub palette: Palette,
    pub tongue: Tongue,
}

pub(crate) struct Overlay {
    pub look: Look,
    /// One per monitor in use.
    windows: Vec<HWND>,
}

impl Overlay {
    pub fn new(look: Look) -> Self {
        Overlay {
            look,
            windows: Vec::new(),
        }
    }

    pub fn draw(&mut self, view: &View<'_>) {
        self.show(&Scene::of(view, &self.look.screens, self.look.tongue), "");
    }

    pub fn message(&mut self, text: &str, screen: Screen) {
        self.show(&[Scene::message(text, screen)], text);
    }

    /// `text` is what a screen reader finds as the name of the window.
    fn show(&mut self, scenes: &[Scene], text: &str) {
        while self.windows.len() > scenes.len() {
            self.windows.pop().into_iter().for_each(destroy);
        }
        while self.windows.len() < scenes.len() {
            let Ok(window) = create() else { return };
            self.windows.push(window);
        }
        for (scene, &window) in scenes.iter().zip(&self.windows) {
            // SAFETY: a window of this thread and a string that outlives the call.
            let _ = unsafe { SetWindowTextW(window, &HSTRING::from(text)) };
            let _ = present(window, scene, &self.look.palette);
        }
    }

    pub fn clear(&mut self) {
        self.windows.drain(..).for_each(destroy);
    }
}

fn destroy(window: HWND) {
    // SAFETY: created on this thread by `create`, destroyed once.
    let _ = unsafe { DestroyWindow(window) };
}

fn create() -> Result<HWND> {
    // SAFETY: the class name is static and the procedure is the system's.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("KeyleapLabels"),
            ..Default::default()
        };
        // Fails after the first time: the class is already there.
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("KeyleapLabels"),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: forwards the untouched arguments.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn present(window: HWND, scene: &Scene, palette: &Palette) -> Result<()> {
    let area = scene.bounds();
    let (width, height) = (area.width(), area.height());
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
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    // SAFETY: `bits` points to width * height pixels owned by `bitmap`, which
    // starts zeroed and outlives the canvas. GDI objects are released in pairs.
    unsafe {
        let memory = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => bitmap,
            Err(error) => {
                let _ = DeleteDC(memory);
                return Err(error);
            }
        };
        let old = SelectObject(memory, bitmap.into());
        let mut canvas = Canvas {
            width,
            height,
            pixels: std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize),
        };
        scene.draw(&mut canvas, (area.left, area.top), palette);
        let _ = GdiFlush();
        let updated = UpdateLayeredWindow(
            window,
            None,
            Some(&POINT {
                x: area.left,
                y: area.top,
            }),
            Some(&SIZE {
                cx: width,
                cy: height,
            }),
            Some(memory),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        updated
    }
}
