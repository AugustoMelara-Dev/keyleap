//! Keys, windows and screenshots, from outside the app.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tagleap_core::geometry::{Point, Rect};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};

pub fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

pub fn wait<T>(limit_ms: u64, mut check: impl FnMut() -> Option<T>) -> Option<T> {
    let started = Instant::now();
    loop {
        if let Some(value) = check() {
            return Some(value);
        }
        if started.elapsed() > Duration::from_millis(limit_ms) {
            return None;
        }
        pause(1);
    }
}

fn event(key: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    }
}

fn send(events: &[INPUT]) {
    // SAFETY: the slice is valid and the size is that of one element.
    unsafe { SendInput(events, size_of::<INPUT>() as i32) };
}

pub fn down(key: VIRTUAL_KEY) {
    send(&[event(key, false)]);
}

pub fn up(key: VIRTUAL_KEY) {
    send(&[event(key, true)]);
}

pub fn tap(key: VIRTUAL_KEY) {
    send(&[event(key, false), event(key, true)]);
}

/// Alt and a key, both released, as fast as a person who knows the shortcut.
pub fn alt(key: VIRTUAL_KEY) -> Instant {
    chord(&[VK_LMENU, key])
}

/// Down in this order, up in the opposite one.
pub fn chord(keys: &[VIRTUAL_KEY]) -> Instant {
    let started = Instant::now();
    let press = keys.iter().map(|&key| event(key, false));
    let release = keys.iter().rev().map(|&key| event(key, true));
    send(&press.chain(release).collect::<Vec<_>>());
    started
}

pub fn pointer() -> Point {
    let mut at = POINT::default();
    // SAFETY: `at` outlives the call.
    let _ = unsafe { GetCursorPos(&mut at) };
    Point { x: at.x, y: at.y }
}

pub fn type_letters(text: &str) {
    for letter in text.bytes() {
        tap(VIRTUAL_KEY(u16::from(letter.to_ascii_uppercase())));
    }
}

pub fn keys_down() -> Vec<i32> {
    (8..=254)
        // SAFETY: plain values.
        .filter(|&code| unsafe { GetAsyncKeyState(code) } < 0)
        .collect()
}

pub struct KillOnDrop(pub Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn spawn(command: &mut Command) -> KillOnDrop {
    try_spawn(command).expect("the test app is missing")
}

pub fn try_spawn(command: &mut Command) -> std::io::Result<KillOnDrop> {
    // Without our stdout: a child that inherits the pipe keeps the caller waiting.
    let quiet = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    quiet.spawn().map(KillOnDrop)
}

/// The win32 fixture, seen from outside.
pub struct Fixture {
    pub window: HWND,
    _process: KillOnDrop,
}

impl Fixture {
    pub fn open() -> Self {
        Self::open_next_to(&[])
    }

    /// Another one, while those are open.
    pub fn open_next_to(others: &[HWND]) -> Self {
        let exe = std::env::current_exe()
            .unwrap()
            .with_file_name("fixture-win32.exe");
        let process = spawn(&mut Command::new(exe));
        let find = || {
            let mut all = windows(|window| class_of(window) == "TagLeapFixture").into_iter();
            all.find(|window| !others.contains(window))
        };
        let window = wait(10_000, find).expect("no fixture window");
        wait(5000, || (front() == window).then_some(())).expect("the fixture is not in front");
        pause(300);
        Fixture {
            window,
            _process: process,
        }
    }

    pub fn said(&self) -> String {
        title_of(self.window)
    }

    /// What was typed into its text field.
    pub fn typed(&self) -> String {
        let mut buffer = [0u16; 256];
        // SAFETY: the buffer outlives the call and its length is passed along.
        let length = unsafe {
            let edit = GetDlgItem(Some(self.window), 900).expect("no text field");
            let (size, text) = (WPARAM(buffer.len()), LPARAM(buffer.as_mut_ptr() as isize));
            SendMessageW(edit, WM_GETTEXT, Some(size), Some(text)).0 as usize
        };
        String::from_utf16_lossy(&buffer[..length])
    }

    pub fn clear_text(&self) {
        // SAFETY: a static string and a window of the fixture.
        unsafe {
            let edit = GetDlgItem(Some(self.window), 900).expect("no text field");
            let _ = SendMessageW(edit, WM_SETTEXT, None, Some(LPARAM(w!("").0 as isize)));
        }
    }

    pub fn button_rect(&self, id: i32) -> Rect {
        let mut rect = RECT::default();
        // SAFETY: `rect` outlives the call.
        unsafe {
            let button = GetDlgItem(Some(self.window), id).expect("no such button");
            GetWindowRect(button, &mut rect).unwrap();
        }
        Rect::new(rect.left, rect.top, rect.right, rect.bottom)
    }

    /// Commands of the fixture itself.
    pub fn post(&self, command: u32, value: usize) {
        // SAFETY: plain values.
        unsafe { PostMessageW(Some(self.window), WM_APP + command, WPARAM(value), LPARAM(0)) }.unwrap();
    }

    pub fn move_to(&self, x: i32, y: i32) {
        // SAFETY: plain values.
        let _ = unsafe {
            SetWindowPos(
                self.window,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
}

pub fn title_of(window: HWND) -> String {
    let mut text = [0u16; 256];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetWindowTextW(window, &mut text) } as usize;
    String::from_utf16_lossy(&text[..length])
}

pub fn class_of(window: HWND) -> String {
    let mut name = [0u16; 128];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;
    String::from_utf16_lossy(&name[..length])
}

/// The visible top-level windows that pass, front to back.
pub fn windows(wanted: impl Fn(HWND) -> bool) -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector passed to EnumWindows just below.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call, while `all` is alive.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    // SAFETY: a handle only.
    all.retain(|&window| unsafe { IsWindowVisible(window) }.as_bool() && wanted(window));
    all
}

/// The sentence the app has on screen, as a screen reader finds it.
pub fn message() -> String {
    let shown = windows(|window| class_of(window) == "TagLeapLabels");
    let mut texts = shown.into_iter().map(title_of);
    texts.find(|text| !text.is_empty()).unwrap_or_default()
}

/// Brings a window to the front, and says whether it got there.
pub fn face(window: HWND) -> bool {
    wait(3000, || {
        if front() != window {
            // SAFETY: a handle only.
            let _ = unsafe { SetForegroundWindow(window) };
            pause(50);
        }
        (front() == window).then_some(())
    })
    .is_some()
}

pub fn front() -> HWND {
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() }
}

/// A plain window on top of everything that does not take the focus. It waits
/// off the screen: opening it is what would.
pub struct Cover {
    window: HWND,
    _process: KillOnDrop,
}

impl Cover {
    pub fn put_on(&self, area: Rect) {
        let (width, height) = (area.width(), area.height());
        let quietly = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: plain values.
        let _ = unsafe { SetWindowPos(self.window, None, area.left, area.top, width, height, quietly) };
    }

    pub fn come_to_front(&self) -> bool {
        face(self.window)
    }
}

pub fn cover() -> Cover {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         Add-Type 'public class Cover : System.Windows.Forms.Form {{ protected override bool ShowWithoutActivation {{ get {{ return true; }} }} }}' -ReferencedAssemblies System.Windows.Forms; \
         $f = New-Object Cover; $f.Text = 'cover'; $f.TopMost = $true; $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; \
         $f.SetBounds({}, {}, {}, {}); [Windows.Forms.Application]::Run($f)",
        -4000, -4000, 100, 100
    );
    let process =
        spawn(Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]));
    let find = || {
        // SAFETY: strings that outlive the call.
        let window = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from("cover")) }.ok()?;
        // SAFETY: a handle only.
        unsafe { IsWindowVisible(window) }.as_bool().then_some(window)
    };
    let window = wait(20_000, find).expect("the cover never opened");
    pause(200);
    Cover {
        window,
        _process: process,
    }
}

/// Private memory of this process, in KB.
pub fn memory_kb() -> usize {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: the structure has the size we say.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size) }.unwrap();
    counters.PrivateUsage / 1024
}

/// The main screen: width, height and its pixels as RGBA.
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

pub fn look() -> Picture {
    // SAFETY: the buffer holds width * height 32-bit pixels, as `info` says;
    // GDI objects are released in pairs.
    let (width, height, mut pixels) = unsafe {
        let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(memory, bitmap.into());
        let _ = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            0,
            0,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memory, old);
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        (width, height, pixels)
    };
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Picture {
        width,
        height,
        pixels,
    }
}

impl Picture {
    /// How much of `area` is not the same in the other one, from 0 to 1.
    pub fn difference(&self, other: &Picture, area: Rect) -> f64 {
        let area = area.intersect(&Rect::new(0, 0, self.width, self.height));
        let mut changed = 0;
        for y in area.top..area.bottom {
            let row = |x: i32| ((y * self.width + x) * 4) as usize;
            let places = (area.left..area.right).map(row);
            changed += places
                .filter(|&at| self.pixels[at..at + 4] != other.pixels[at..at + 4])
                .count();
        }
        changed as f64 / area.area().max(1) as f64
    }
}

pub fn save_screen(path: &Path) {
    let Picture {
        width,
        height,
        pixels,
    } = look();
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
}
