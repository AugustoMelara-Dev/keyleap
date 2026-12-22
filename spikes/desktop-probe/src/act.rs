//! Clicks by UI Automation pattern against clicks by simulated input, on
//! elements that say what happened to them; and whether open menus survive.

use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result};

use crate::probe::{KeyHook, Overlay, click, foreground, on_uia_thread, save_screen, send, start, tap};
use crate::read::{CLICKABLE, any_of, cache_request, open};

fn title(window: HWND) -> String {
    let mut text = [0u16; 256];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetWindowTextW(window, &mut text) } as usize;
    String::from_utf16_lossy(&text[..length])
}

fn wait_title(window: HWND, id: &str) -> Option<f64> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(1200) {
        if title(window).contains(id) {
            return Some(started.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

fn right_click(x: i32, y: i32) {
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
    send(&[event(MOUSEEVENTF_RIGHTDOWN), event(MOUSEEVENTF_RIGHTUP)]);
}

pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let out = start()?;
    let page = std::env::current_dir()?.join("spikes/desktop-probe/clicks.html");
    let page = format!("file:///{}", page.display().to_string().replace('\\', "/"));
    let mut edge = Command::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe");
    edge.arg(format!(
        "--user-data-dir={}",
        std::env::temp_dir().join("probe-act").display()
    ))
    .args(["--no-first-run", "--no-default-browser-check"])
    .arg(page);
    let (window, _edge) = open(&mut edge, "Chrome_WidgetWin_1")?;
    let raw = window.0 as isize;
    on_uia_thread(move |uia| {
        // SAFETY: runs on the COM-initialised UI Automation thread; nothing leaves it.
        unsafe { compare(uia, HWND(raw as _)) }
    })?;
    save_screen(&out.join("act-clicks.png"))?;

    // Menus: right click opens one, then labels and the hook go on top of it.
    right_click(500, 600);
    std::thread::sleep(Duration::from_millis(900));
    menu_survives("Edge context menu", window, &out.join("act-menu-edge.png"))?;

    let mut explorer = Command::new("explorer.exe");
    explorer.arg(r"C:\Windows\System32");
    let (window, _explorer) = open(&mut explorer, "CabinetWClass")?;
    let raw = window.0 as isize;
    on_uia_thread(move |uia| {
        // SAFETY: runs on the COM-initialised UI Automation thread; nothing leaves it.
        unsafe { explorer_items(uia, HWND(raw as _)) }
    })?;
    right_click(640, 420);
    std::thread::sleep(Duration::from_millis(1800));
    menu_survives(
        "Explorer context menu",
        window,
        &out.join("act-menu-explorer.png"),
    )?;
    Ok(())
}

fn menu_survives(
    name: &str,
    _window: HWND,
    shot: &std::path::Path,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let items = || {
        on_uia_thread(|uia| {
            // SAFETY: runs on the COM-initialised UI Automation thread.
            unsafe {
                let condition = any_of(uia, &[UIA_MenuItemControlTypeId])?;
                let focused = uia
                    .GetFocusedElement()
                    .and_then(|e| e.CurrentControlType())
                    .map(|t| t.0);
                let mut total = 0;
                for class in [
                    "#32768",
                    "Chrome_WidgetWin_1",
                    "Chrome_WidgetWin_2",
                    "Microsoft.UI.Content.PopupWindowSiteBridge",
                    "Xaml_WindowedPopupClass",
                ] {
                    for popup in crate::read::windows_of_class(class) {
                        if let Ok(root) = uia.ElementFromHandle(popup)
                            && let Ok(found) = root.FindAll(TreeScope_Descendants, &condition)
                        {
                            total += found.Length().unwrap_or(0);
                        }
                    }
                }
                Ok((total, focused.ok()))
            }
        })
    };
    let before = items()?;
    let front = foreground();
    let overlay = Overlay::new(520, 440, "K")?;
    let hook = KeyHook::install()?;
    std::thread::sleep(Duration::from_millis(500));
    tap(VK_K);
    let key = hook.wait_key(Duration::from_secs(2));
    save_screen(shot)?;
    let after = items()?;
    drop(hook);
    drop(overlay);
    println!(
        "{name}: menu items before {before:?}, with label and hook {after:?}, key seen {}, foreground unchanged {}",
        key == Some(u32::from(VK_K.0)),
        foreground() == front
    );
    tap(VK_ESCAPE);
    tap(VK_ESCAPE);
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// # Safety
/// COM must be initialised on this thread.
unsafe fn compare(uia: &IUIAutomation, window: HWND) -> Result<()> {
    // SAFETY: as documented above.
    unsafe {
        let root = uia.ElementFromHandle(window)?;
        let condition = any_of(uia, &CLICKABLE)?;
        let request = cache_request(uia, true)?;
        let _ = root.FindAllBuildCache(TreeScope_Descendants, &condition, &request)?;
        std::thread::sleep(Duration::from_secs(2));
        println!("\n== pattern against input, Edge");
        let found = root.FindAllBuildCache(TreeScope_Descendants, &condition, &request)?;
        for i in 0..found.Length()? {
            let element = found.GetElement(i)?;
            let name = String::from_utf16_lossy(&element.CachedName()?);
            let Some(id) = name.split_whitespace().find(|w| w.starts_with("case-")) else {
                continue;
            };
            let r = element.CachedBoundingRectangle()?;
            let _ = SetWindowTextW(window, windows::core::w!("reset"));
            let used = act(&element);
            let started = Instant::now();
            let by_pattern = wait_title(window, &format!("[{id}:"));
            let pattern_title = title(window);
            reset(window);
            click((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            let by_input = wait_title(window, &format!("[{id}:"));
            let input_title = title(window);
            tap(VK_ESCAPE);
            println!(
                "  {id:<20} type {} pattern {used:<16} -> {by_pattern:?} {:?} | input -> {by_input:?} {:?} ({:.0} ms)",
                element.CachedControlType()?.0,
                event_of(&pattern_title),
                event_of(&input_title),
                started.elapsed().as_secs_f64() * 1000.0
            );
            reset(window);
        }
        Ok(())
    }
}

fn reset(window: HWND) {
    // The page puts its title back when it sees F8.
    tap(VK_F8);
    let _ = wait_title(window, "[ready]");
}

fn event_of(title: &str) -> &str {
    title.split(['[', ']']).nth(1).unwrap_or("-")
}

/// # Safety
/// COM must be initialised on this thread.
unsafe fn act(element: &IUIAutomationElement) -> &'static str {
    // SAFETY: as documented above.
    unsafe {
        if let Ok(p) = element
            .GetCurrentPattern(UIA_InvokePatternId)
            .and_then(|p| p.cast::<IUIAutomationInvokePattern>())
        {
            return if p.Invoke().is_ok() {
                "invoke"
            } else {
                "invoke failed"
            };
        }
        if let Ok(p) = element
            .GetCurrentPattern(UIA_TogglePatternId)
            .and_then(|p| p.cast::<IUIAutomationTogglePattern>())
        {
            return if p.Toggle().is_ok() {
                "toggle"
            } else {
                "toggle failed"
            };
        }
        if let Ok(p) = element
            .GetCurrentPattern(UIA_SelectionItemPatternId)
            .and_then(|p| p.cast::<IUIAutomationSelectionItemPattern>())
        {
            return if p.Select().is_ok() {
                "select"
            } else {
                "select failed"
            };
        }
        if let Ok(p) = element
            .GetCurrentPattern(UIA_ExpandCollapsePatternId)
            .and_then(|p| p.cast::<IUIAutomationExpandCollapsePattern>())
        {
            return if p.Expand().is_ok() {
                "expand"
            } else {
                "expand failed"
            };
        }
        "none"
    }
}

/// What does `Invoke` mean for a file? Asks for the first folder item.
///
/// # Safety
/// COM must be initialised on this thread.
unsafe fn explorer_items(uia: &IUIAutomation, window: HWND) -> Result<()> {
    // SAFETY: as documented above.
    unsafe {
        println!("\n== Explorer items");
        let root = uia.ElementFromHandle(window)?;
        let condition = any_of(uia, &[UIA_ListItemControlTypeId])?;
        let request = cache_request(uia, true)?;
        let found = root.FindAllBuildCache(TreeScope_Descendants, &condition, &request)?;
        println!("  list items: {}", found.Length()?);
        for i in 0..found.Length()? {
            let element = found.GetElement(i)?;
            let r = element.CachedBoundingRectangle()?;
            if element.CachedIsOffscreen()?.as_bool() || r.bottom <= r.top || r.left < 200 {
                continue;
            }
            let before = title(window);
            click((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            std::thread::sleep(Duration::from_millis(900));
            let after_click = title(window);
            let used = act(&element);
            std::thread::sleep(Duration::from_millis(1500));
            println!(
                "  click navigates: {}; pattern {used} navigates: {}",
                before != after_click,
                after_click != title(window)
            );
            break;
        }
        Ok(())
    }
}
