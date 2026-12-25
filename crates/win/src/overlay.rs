//! Labels on screen: click-through windows that never take the focus. They
//! exist only while there is something to show.

use tagleap_core::geometry::{Rect, Screen};
use tagleap_core::lens::Picture;
use tagleap_core::paint::Palette;
use tagleap_core::raster::Canvas;
use tagleap_core::scene::Scene;
use tagleap_core::session::View;
use tagleap_core::words::Tongue;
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
    /// The screen as it was before the grid, while the grid is open.
    before: Option<(Rect, Surface)>,
}

impl Overlay {
    pub fn new(look: Look) -> Self {
        Overlay {
            look,
            windows: Vec::new(),
            before: None,
        }
    }

    pub fn draw(&mut self, view: &View<'_>) {
        match view {
            View::Grid(grid) if self.before.is_none() => {
                let here = |s: &&Screen| s.area.contains(grid.area.center());
                let area = self.look.screens.iter().find(here).map(|s| s.area);
                self.before = area.and_then(|area| Some((area, Surface::of_screen(area)?)));
            }
            View::Grid(_) => {}
            _ => self.before = None,
        }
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
            let under = self.before.as_mut().map(|(area, surface)| Picture {
                area: *area,
                pixels: surface.pixels(),
            });
            let _ = present(window, scene, &self.look.palette, under);
        }
    }

    pub fn clear(&mut self) {
        self.before = None;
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
            lpszClassName: w!("TagLeapLabels"),
            ..Default::default()
        };
        // Fails after the first time: the class is already there.
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("TagLeapLabels"),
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

/// Pixels of ours that GDI can also read and write. Zeroed at first.
pub(crate) struct Surface {
    pub(crate) memory: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    size: SIZE,
}

impl Surface {
    pub(crate) fn new(width: i32, height: i32) -> Result<Self> {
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
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the bitmap and outlives the call. What is
        // created here is released in `drop`, or right now if it failed.
        unsafe {
            let memory = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0);
            let bitmap = bitmap.inspect_err(|_| {
                let _ = DeleteDC(memory);
            })?;
            Ok(Surface {
                memory,
                bitmap,
                old: SelectObject(memory, bitmap.into()),
                bits: bits.cast(),
                size: SIZE {
                    cx: width,
                    cy: height,
                },
            })
        }
    }

    /// What this part of the screen shows now. It stays in memory, only while
    /// the grid is open, to enlarge the part already chosen.
    fn of_screen(area: Rect) -> Option<Self> {
        let surface = Surface::new(area.width(), area.height()).ok()?;
        // SAFETY: both contexts are valid during the call; the one of the
        // screen is given back.
        unsafe {
            let screen = GetDC(None);
            let SIZE { cx, cy } = surface.size;
            let copied = BitBlt(
                surface.memory,
                0,
                0,
                cx,
                cy,
                Some(screen),
                area.left,
                area.top,
                SRCCOPY,
            );
            ReleaseDC(None, screen);
            copied.ok()?;
        }
        Some(surface)
    }

    pub(crate) fn pixels(&mut self) -> &mut [u32] {
        let length = self.size.cx as usize * self.size.cy as usize;
        // SAFETY: `bits` points to that many pixels, alive as long as the
        // bitmap. `GdiFlush` ends what GDI was still writing on them.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, length)
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: created in `new`, released once and in the opposite order.
        unsafe {
            SelectObject(self.memory, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.memory);
        }
    }
}

fn present(window: HWND, scene: &Scene, palette: &Palette, under: Option<Picture<'_>>) -> Result<()> {
    let area = scene.bounds();
    let (width, height) = (area.width(), area.height());
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    let mut surface = Surface::new(width, height)?;
    let mut canvas = Canvas {
        width,
        height,
        pixels: surface.pixels(),
    };
    scene.draw(&mut canvas, (area.left, area.top), palette, under);
    // SAFETY: a window of this thread, and values that outlive the call.
    unsafe {
        let updated = UpdateLayeredWindow(
            window,
            None,
            Some(&POINT {
                x: area.left,
                y: area.top,
            }),
            Some(&surface.size),
            Some(surface.memory),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        updated
    }
}
