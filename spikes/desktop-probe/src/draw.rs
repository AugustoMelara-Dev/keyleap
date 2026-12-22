//! Two ways to put 300 labels on screen: a layered window updated from memory,
//! and DirectComposition. Same pixels, same sizes; only the route differs.

use std::time::Instant;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};

use crate::probe::{bitmap_info, save_screen, start, window_proc};
use crate::read::private_memory;

const EXE: &str = "desktop-probe.exe";

pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let out = start()?;
    // SAFETY: no pointers.
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    println!(
        "screen {width}x{height}, process starts at {:.1} MB private",
        private_memory(EXE)
    );
    let labels: Vec<(i32, i32)> = (0..300)
        .map(|i| (8 + (i % 20) * (width / 20), 8 + (i / 20) * (height / 15)))
        .collect();

    let window = layered_window(width, height, WS_EX_LAYERED)?;
    let mut times = Vec::new();
    let mut flushed = Vec::new();
    let mut canvas = Canvas::new(width, height)?;
    for round in 0..40 {
        // SAFETY: handle only.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        let started = Instant::now();
        canvas.draw(&labels, round);
        canvas.present(window)?;
        // SAFETY: handle only.
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        // SAFETY: no arguments.
        let _ = unsafe { DwmFlush() };
        flushed.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    report("layered window", &mut times, &mut flushed);
    println!(
        "  first {:.2} ms, private memory with it on screen {:.1} MB",
        times[0],
        private_memory(EXE)
    );
    save_screen(&out.join("draw-layered.png"))?;
    drop(canvas);
    // SAFETY: created on this thread.
    unsafe { DestroyWindow(window)? };
    println!("  after releasing it {:.1} MB", private_memory(EXE));

    let started = Instant::now();
    let window = layered_window(width, height, WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED)?;
    let composition = Composition::new(window, width, height)?;
    println!(
        "composition devices ready in {:.1} ms on {:?}",
        started.elapsed().as_secs_f64() * 1000.0,
        composition.driver
    );
    let mut canvas = Canvas::new(width, height)?;
    let (mut times, mut flushed) = (Vec::new(), Vec::new());
    for round in 0..40 {
        // SAFETY: handle only.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        let started = Instant::now();
        canvas.draw(&labels, round);
        composition.present(&canvas)?;
        // SAFETY: handle only.
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        // SAFETY: no arguments.
        let _ = unsafe { DwmFlush() };
        flushed.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    report("DirectComposition", &mut times, &mut flushed);
    println!("  private memory with it on screen {:.1} MB", private_memory(EXE));
    save_screen(&out.join("draw-composition.png"))?;
    drop((composition, canvas));
    // SAFETY: created on this thread.
    unsafe { DestroyWindow(window)? };
    println!("  after releasing it {:.1} MB", private_memory(EXE));
    Ok(())
}

fn report(name: &str, times: &mut [f64], flushed: &mut [f64]) {
    let line = |values: &mut [f64]| {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        format!(
            "p50 {:.2} p95 {:.2} max {:.2}",
            sorted[20], sorted[37], sorted[39]
        )
    };
    println!(
        "{name}: 300 labels, call {} ms; until composed {} ms",
        line(times),
        line(flushed)
    );
}

fn layered_window(width: i32, height: i32, extra: WINDOW_EX_STYLE) -> Result<HWND> {
    // SAFETY: static strings; the class has a valid procedure.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("probe-canvas"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            extra | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("probe-canvas"),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

/// A premultiplied BGRA bitmap the size of the screen.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Result<Self> {
        // SAFETY: released in `Drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(dc),
                &bitmap_info(width, height),
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            )?;
            let old = SelectObject(dc, bitmap.into());
            Ok(Canvas {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }

    fn pixels(&self) -> &[u32] {
        // SAFETY: the DIB holds exactly width * height pixels and lives as long as `self`.
        unsafe { std::slice::from_raw_parts(self.bits, (self.width * self.height) as usize) }
    }

    fn draw(&mut self, labels: &[(i32, i32)], round: u32) {
        // SAFETY: as in `pixels`; `&mut self` makes it unique.
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize) };
        pixels.fill(0);
        for &(x, y) in labels {
            for row in y..(y + 20).min(self.height) {
                let start = (row * self.width + x) as usize;
                pixels[start..start + 28].fill(0xFF18_1818 + round);
            }
        }
    }

    fn present(&self, window: HWND) -> Result<()> {
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: every pointer refers to a local that outlives the call.
        unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&origin),
                Some(&size),
                Some(self.dc),
                Some(&origin),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: created in `new`, released once.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Composition {
    context: ID3D11DeviceContext,
    device: IDCompositionDevice,
    surface: IDCompositionSurface,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    driver: D3D_DRIVER_TYPE,
}

impl Composition {
    fn new(window: HWND, width: i32, height: i32) -> Result<Self> {
        // SAFETY: standard device creation; out pointers are live locals.
        unsafe {
            let (mut d3d, mut context) = (None, None);
            let mut driver = D3D_DRIVER_TYPE_HARDWARE;
            let mut create = |kind| {
                D3D11CreateDevice(
                    None,
                    kind,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    Some(&mut context),
                )
            };
            if create(driver).is_err() {
                driver = D3D_DRIVER_TYPE_WARP;
                create(driver)?;
            }
            let d3d: ID3D11Device = d3d.expect("device");
            let dxgi: IDXGIDevice = d3d.cast()?;
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = device.CreateTargetForHwnd(window, true)?;
            let visual = device.CreateVisual()?;
            let surface = device.CreateSurface(
                width as u32,
                height as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            visual.SetContent(&surface)?;
            target.SetRoot(&visual)?;
            Ok(Composition {
                context: context.expect("context"),
                device,
                surface,
                _target: target,
                _visual: visual,
                driver,
            })
        }
    }

    fn present(&self, canvas: &Canvas) -> Result<()> {
        // SAFETY: the texture region has the same size as the canvas and the
        // draw is closed before committing.
        unsafe {
            let mut offset = POINT::default();
            let texture: ID3D11Texture2D = self.surface.BeginDraw(None, &mut offset)?;
            let area = D3D11_BOX {
                left: offset.x as u32,
                top: offset.y as u32,
                front: 0,
                right: (offset.x + canvas.width) as u32,
                bottom: (offset.y + canvas.height) as u32,
                back: 1,
            };
            self.context.UpdateSubresource(
                &texture,
                0,
                Some(&area),
                canvas.pixels().as_ptr().cast(),
                (canvas.width * 4) as u32,
                0,
            );
            self.surface.EndDraw()?;
            self.device.Commit()
        }
    }
}
