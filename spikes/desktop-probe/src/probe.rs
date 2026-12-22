use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

struct Item {
    name: String,
    kind: i32,
    rect: RECT,
}

/// Prepares the process and returns the evidence directory.
pub fn start() -> std::result::Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or("evidence".into()));
    std::fs::create_dir_all(&out)?;
    // SAFETY: plain call, no pointers.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    Ok(out)
}

pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let out = start()?;
    describe_session();

    // Without our stdout: a child that inherits the pipe keeps the caller waiting.
    let _child = KillOnDrop(
        Command::new("notepad.exe")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let notepad = wait_for("Notepad window", 20, || {
        // SAFETY: both strings are static and null terminated.
        unsafe { FindWindowW(w!("Notepad"), PCWSTR::null()) }.ok()
    })?;
    // SAFETY: `notepad` is a window handle; a stale one only makes these fail.
    unsafe {
        let _ = ShowWindow(notepad, SW_RESTORE);
        SetWindowPos(notepad, None, 120, 90, 760, 480, SWP_NOZORDER)?;
        let _ = SetForegroundWindow(notepad);
    }
    std::thread::sleep(Duration::from_millis(1500));
    println!("foreground is notepad: {}", foreground() == notepad);

    let (items, timings) = read_elements(notepad)?;
    println!("UI Automation: {} elements, runs in ms: {timings:?}", items.len());
    for item in &items {
        println!(
            "  type {} {:?} {:?}",
            item.kind,
            item.name,
            (item.rect.left, item.rect.top, item.rect.right, item.rect.bottom)
        );
    }
    save_screen(&out.join("1-before.png"))?;

    // Round 1: a button whose effect Windows itself can confirm.
    let maximize = items
        .iter()
        .find(|i| i.kind == UIA_ButtonControlTypeId.0 && i.name.starts_with("Maxim"))
        .ok_or("no Maximize button in the tree")?;
    round(&out, "2-label-maximize", notepad, maximize, VK_S, "S")?;
    wait_for("Notepad maximized", 5, || {
        // SAFETY: handle only.
        unsafe { IsZoomed(notepad) }.as_bool().then_some(())
    })?;
    println!("PASS click landed: Notepad reports it is maximized");
    save_screen(&out.join("3-after-maximize.png"))?;

    // Round 2: a menu, which closes by itself if anything steals the focus.
    let (items, _) = read_elements(notepad)?;
    let file = items
        .iter()
        .find(|i| i.kind == UIA_MenuItemControlTypeId.0 && i.name == "File")
        .ok_or("no File menu in the tree")?;
    round(&out, "4-label-file", notepad, file, VK_A, "A")?;
    let menu = wait_for("File menu open", 5, || {
        // SAFETY: static class name for the system menu window.
        let menu = unsafe { FindWindowW(w!("#32768"), PCWSTR::null()) }.ok()?;
        // SAFETY: handle only.
        unsafe { IsWindowVisible(menu) }.as_bool().then_some(menu)
    })?;
    println!("PASS click landed: the File menu is open");
    save_screen(&out.join("5-menu-open.png"))?;

    // Does an open menu survive our overlay?
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call.
    unsafe { GetWindowRect(menu, &mut rect)? };
    let overlay = Overlay::new(rect.left + 6, rect.top + 6, "D")?;
    std::thread::sleep(Duration::from_millis(400));
    // SAFETY: handle only.
    let alive = unsafe { IsWindowVisible(menu) }.as_bool();
    println!(
        "{} menu stays open under the overlay",
        if alive { "PASS" } else { "FAIL" }
    );
    save_screen(&out.join("6-menu-with-label.png"))?;
    drop(overlay);
    tap(VK_ESCAPE);
    tap(VK_ESCAPE);

    // The keys pressed while labels were up must never have reached Notepad.
    let text = editor_text(notepad)?;
    println!(
        "notepad text after both rounds: {} characters",
        text.chars().count()
    );
    if !text.is_empty() {
        return Err("a captured key leaked into Notepad".into());
    }
    println!("PASS no captured key reached Notepad");

    // Counter-check: without the hook the same key must arrive, otherwise the
    // test above proves nothing.
    tap(VK_S);
    std::thread::sleep(Duration::from_millis(500));
    let text = editor_text(notepad)?;
    if text != "s" {
        return Err(format!(
            "control key did not arrive, got {} characters",
            text.chars().count()
        )
        .into());
    }
    println!("PASS control: with no labels on screen the key does arrive");
    save_screen(&out.join("7-control.png"))?;
    println!("PROBE PASSED");
    Ok(())
}

/// Shows the label, waits for the key, clicks the element.
fn round(
    out: &std::path::Path,
    shot: &str,
    target: HWND,
    item: &Item,
    key: VIRTUAL_KEY,
    letter: &str,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let overlay = Overlay::new(item.rect.left, item.rect.top, letter)?;
    println!(
        "label {letter} over {:?}, drawn in {} us",
        item.name,
        started.elapsed().as_micros()
    );
    let hook = KeyHook::install()?;
    std::thread::sleep(Duration::from_millis(500));
    save_screen(&out.join(format!("{shot}.png")))?;
    tap(key);
    let seen = hook
        .wait_key(Duration::from_secs(2))
        .ok_or("the hook received no key")?;
    drop(hook);
    println!("PASS hook received key {seen:#x}, expected {:#x}", key.0);
    if foreground() != target {
        return Err("the overlay stole the focus".into());
    }
    println!("PASS focus stayed on Notepad");
    drop(overlay);
    if seen != u32::from(key.0) {
        return Err("wrong key".into());
    }
    click(
        (item.rect.left + item.rect.right) / 2,
        (item.rect.top + item.rect.bottom) / 2,
    );
    Ok(())
}

pub struct KillOnDrop(pub Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn describe_session() {
    // SAFETY: every out pointer refers to a live local; handles are checked.
    unsafe {
        let mut session = u32::MAX;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        let desktop = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS);
        println!("session {session}, input desktop opens: {}", desktop.is_ok());
        if let Ok(desktop) = desktop {
            let mut name = [0u16; 64];
            let mut needed = 0;
            let _ = GetUserObjectInformationW(
                HANDLE(desktop.0),
                UOI_NAME,
                Some(name.as_mut_ptr().cast()),
                128,
                Some(&mut needed),
            );
            println!(
                "input desktop name: {}",
                String::from_utf16_lossy(&name).trim_end_matches('\0')
            );
            let _ = CloseDesktop(desktop);
        }
        println!(
            "virtual screen {}x{}, monitors {}, dpi {}",
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            GetSystemMetrics(SM_CMONITORS),
            GetDpiForSystem()
        );
    }
}

pub fn foreground() -> HWND {
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() }
}

pub fn wait_for<T>(
    what: &str,
    seconds: u64,
    mut check: impl FnMut() -> Option<T>,
) -> std::result::Result<T, String> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if let Some(value) = check() {
            return Ok(value);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("timed out waiting for: {what}"))
}

/// Runs `job` on its own MTA thread that owns no window.
pub fn on_uia_thread<T: Send>(job: impl FnOnce(&IUIAutomation) -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                // SAFETY: COM is initialised on this thread before it is used,
                // and `job` drops its interfaces before the thread ends.
                unsafe {
                    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                    let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
                    job(&uia)
                }
            })
            .join()
            .expect("UI Automation thread panicked")
    })
}

fn read_elements(window: HWND) -> Result<(Vec<Item>, Vec<f64>)> {
    let window = window.0 as isize;
    on_uia_thread(move |uia| {
        // SAFETY: interfaces created and used on this thread.
        unsafe {
            let request = uia.CreateCacheRequest()?;
            for property in [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
            ] {
                request.AddProperty(property)?;
            }
            request.SetAutomationElementMode(AutomationElementMode_None)?;
            let root = uia.ElementFromHandle(HWND(window as _))?;
            let condition = uia.ControlViewCondition()?;
            let mut timings = Vec::new();
            let mut items = Vec::new();
            for _ in 0..5 {
                let started = Instant::now();
                let found = root.FindAllBuildCache(TreeScope_Descendants, &condition, &request)?;
                items.clear();
                for i in 0..found.Length()? {
                    let element = found.GetElement(i)?;
                    items.push(Item {
                        name: String::from_utf16_lossy(&element.CachedName()?),
                        kind: element.CachedControlType()?.0,
                        rect: element.CachedBoundingRectangle()?,
                    });
                }
                timings.push((started.elapsed().as_secs_f64() * 10_000.0).round() / 10.0);
            }
            Ok((items, timings))
        }
    })
}

fn editor_text(window: HWND) -> Result<String> {
    // SAFETY: the buffer outlives the calls and its length is passed along.
    unsafe {
        let edit = FindWindowExW(Some(window), None, w!("Edit"), PCWSTR::null())?;
        let length = SendMessageW(edit, WM_GETTEXTLENGTH, None, None).0 as usize;
        let mut buffer = vec![0u16; length + 1];
        SendMessageW(
            edit,
            WM_GETTEXT,
            Some(WPARAM(buffer.len())),
            Some(LPARAM(buffer.as_mut_ptr() as isize)),
        );
        Ok(String::from_utf16_lossy(&buffer[..length]))
    }
}

// --- keyboard -------------------------------------------------------------

static SENDER: Mutex<Option<mpsc::Sender<u32>>> = Mutex::new(None);
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub struct KeyHook {
    keys: mpsc::Receiver<u32>,
    thread_id: u32,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl KeyHook {
    pub fn install() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let (sender, keys) = mpsc::channel();
        *SENDER.lock().unwrap() = Some(sender);
        let (ready, is_ready) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            static ID: AtomicU32 = AtomicU32::new(0);
            // SAFETY: the hook is removed on this same thread before it ends,
            // and `on_key` is a static function.
            unsafe {
                ID.store(
                    windows::Win32::System::Threading::GetCurrentThreadId(),
                    Ordering::SeqCst,
                );
                let module = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
                ACTIVE.store(hook.is_ok(), Ordering::SeqCst);
                let _ = ready.send((hook.is_ok(), ID.load(Ordering::SeqCst)));
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {}
                ACTIVE.store(false, Ordering::SeqCst);
                if let Ok(hook) = hook {
                    let _ = UnhookWindowsHookEx(hook);
                }
            }
        });
        let (ok, thread_id) = is_ready.recv()?;
        let hook = KeyHook {
            keys,
            thread_id,
            thread: Some(thread),
        };
        if ok {
            Ok(hook)
        } else {
            Err("SetWindowsHookExW failed".into())
        }
    }

    pub fn wait_key(&self, limit: Duration) -> Option<u32> {
        let key = self.keys.recv_timeout(limit).ok();
        // Let the matching key-up go through the hook too.
        std::thread::sleep(Duration::from_millis(100));
        key
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        // SAFETY: the thread is alive until it reads this message.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && ACTIVE.load(Ordering::SeqCst) {
        // SAFETY: for HC_ACTION Windows passes a valid KBDLLHOOKSTRUCT.
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if wparam.0 as u32 == WM_KEYDOWN
            && let Some(sender) = SENDER.lock().unwrap().as_ref()
        {
            let _ = sender.send(key.vkCode);
        }
        return LRESULT(1);
    }
    // SAFETY: forwards the untouched arguments.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub fn tap(key: VIRTUAL_KEY) {
    let event = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    send(&[event(KEYBD_EVENT_FLAGS(0)), event(KEYEVENTF_KEYUP)]);
}

pub fn click(x: i32, y: i32) {
    // SAFETY: no pointers.
    let _ = unsafe { SetCursorPos(x, y) };
    let event = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    send(&[event(MOUSEEVENTF_LEFTDOWN), event(MOUSEEVENTF_LEFTUP)]);
}

pub fn send(events: &[INPUT]) {
    // SAFETY: the slice is valid and the size is that of one element.
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    println!("SendInput accepted {sent} of {}", events.len());
}

// --- drawing --------------------------------------------------------------

pub struct Overlay(HWND);

impl Overlay {
    pub fn new(x: i32, y: i32, letter: &str) -> Result<Self> {
        const SIZE_PX: i32 = 24;
        // SAFETY: GDI objects are created, selected and released here in pairs;
        // `bits` points to SIZE_PX * SIZE_PX pixels owned by `bitmap`.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: w!("probe-label"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                w!("probe-label"),
                PCWSTR::null(),
                WS_POPUP,
                x,
                y,
                SIZE_PX,
                SIZE_PX,
                None,
                None,
                Some(instance),
                None,
            )?;
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let info = bitmap_info(SIZE_PX, SIZE_PX);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old_bitmap = SelectObject(memory, bitmap.into());
            let area = RECT {
                left: 0,
                top: 0,
                right: SIZE_PX,
                bottom: SIZE_PX,
            };
            let brush = CreateSolidBrush(COLORREF(0x0018_1818));
            FillRect(memory, &area, brush);
            let font = CreateFontW(
                18,
                0,
                0,
                0,
                700,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let old_font = SelectObject(memory, font.into());
            SetTextColor(memory, COLORREF(0x00FF_FFFF));
            SetBkMode(memory, TRANSPARENT);
            let mut text: Vec<u16> = letter.encode_utf16().collect();
            let mut text_area = area;
            DrawTextW(
                memory,
                &mut text,
                &mut text_area,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let _ = GdiFlush();
            // GDI leaves alpha at zero; the label is opaque.
            for pixel in std::slice::from_raw_parts_mut(bits.cast::<u32>(), (SIZE_PX * SIZE_PX) as usize) {
                *pixel |= 0xFF00_0000;
            }
            let position = POINT { x, y };
            let size = SIZE {
                cx: SIZE_PX,
                cy: SIZE_PX,
            };
            let origin = POINT::default();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let updated = UpdateLayeredWindow(
                window,
                Some(screen),
                Some(&position),
                Some(&size),
                Some(memory),
                Some(&origin),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            SelectObject(memory, old_font);
            SelectObject(memory, old_bitmap);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            updated?;
            Ok(Overlay(window))
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: created on this thread by `Overlay::new`.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: forwards the untouched arguments.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

pub fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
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
    }
}

pub fn save_screen(path: &std::path::Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
    // SAFETY: the buffer holds width * height 32-bit pixels, as `info` says;
    // GDI objects are released in pairs.
    let (width, height, mut pixels) = unsafe {
        let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(memory, bitmap.into());
        BitBlt(memory, 0, 0, width, height, Some(screen), 0, 0, SRCCOPY)?;
        SelectObject(memory, old);
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let mut info = bitmap_info(width, height);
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
        (width as u32, height as u32, pixels)
    };
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let mut encoder = png::Encoder::new(std::fs::File::create(path)?, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;
    println!("saved {} ({})", path.display(), format_args!("{width}x{height}"));
    Ok(())
}
