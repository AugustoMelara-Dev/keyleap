//! How long it takes to read what can be clicked, per app and per strategy.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, Result};

use crate::probe::{KillOnDrop, on_uia_thread, save_screen, start, wait_for};

type Any<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const CLICKABLE: [UIA_CONTROLTYPE_ID; 15] = [
    UIA_ButtonControlTypeId,
    UIA_SplitButtonControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_TreeItemControlTypeId,
    UIA_DataItemControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_ComboBoxControlTypeId,
    UIA_EditControlTypeId,
    UIA_HeaderItemControlTypeId,
    UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId,
];

struct App {
    name: &'static str,
    command: Command,
    class: &'static str,
    /// Exe name whose private memory is summed before and after waking.
    process: &'static str,
}

fn apps() -> Vec<App> {
    let page = std::env::current_dir()
        .unwrap()
        .join("spikes/desktop-probe/page.html");
    let page = format!("file:///{}", page.display().to_string().replace('\\', "/"));
    let temp = std::env::temp_dir();
    let mut list = Vec::new();
    let mut explorer = Command::new("explorer.exe");
    explorer.arg(r"C:\Windows\System32");
    list.push(App {
        name: "explorer",
        command: explorer,
        class: "CabinetWClass",
        process: "explorer.exe",
    });
    for (name, exe, process) in [
        (
            "edge",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            "msedge.exe",
        ),
        (
            "chrome",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "chrome.exe",
        ),
    ] {
        let mut command = Command::new(exe);
        command
            .arg(format!(
                "--user-data-dir={}",
                temp.join(format!("probe-{name}")).display()
            ))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-features=msEdgeSidebarV2",
            ])
            .arg("--new-window")
            .arg(&page);
        list.push(App {
            name,
            command,
            class: "Chrome_WidgetWin_1",
            process,
        });
    }
    let mut firefox = Command::new(r"C:\Program Files\Mozilla Firefox\firefox.exe");
    firefox
        .args(["-no-remote", "-profile"])
        .arg(temp.join("probe-firefox"))
        .arg(&page);
    let _ = std::fs::create_dir_all(temp.join("probe-firefox"));
    let _ = std::fs::write(
        temp.join("probe-firefox").join("user.js"),
        "user_pref(\"termsofuse.bypassNotification\", true);\nuser_pref(\"browser.aboutwelcome.enabled\", false);\nuser_pref(\"datareporting.policy.dataSubmissionPolicyBypassNotification\", true);\nuser_pref(\"browser.shell.checkDefaultBrowser\", false);\n",
    );
    list.push(App {
        name: "firefox",
        command: firefox,
        class: "MozillaWindowClass",
        process: "firefox.exe",
    });
    if let Ok(code) = std::env::var("CODE_EXE") {
        let mut command = Command::new(code);
        command
            .arg(format!("--user-data-dir={}", temp.join("probe-code").display()))
            .args([
                "--disable-workspace-trust",
                "--skip-welcome",
                "--skip-release-notes",
                "--new-window",
            ])
            .arg(std::env::current_dir().unwrap())
            .arg("Cargo.lock");
        list.push(App {
            name: "vscode",
            command,
            class: "Chrome_WidgetWin_1",
            process: "Code.exe",
        });
    }
    list
}

pub fn run() -> Any<()> {
    let out = start()?;
    let only = std::env::args().nth(3);
    for mut app in apps() {
        if only.as_deref().is_some_and(|o| o != app.name) {
            continue;
        }
        if let Err(error) = measure(&mut app, &out) {
            println!("{}: FAILED {error}", app.name);
        }
    }
    Ok(())
}

pub fn windows_of_class(class: &str) -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector passed to EnumWindows just below.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call, while `all` is alive.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all.retain(|&window| {
        let mut name = [0u16; 128];
        // SAFETY: the buffer outlives the call.
        let length = unsafe { GetClassNameW(window, &mut name) } as usize;
        // SAFETY: handle only.
        String::from_utf16_lossy(&name[..length]) == class && unsafe { IsWindowVisible(window) }.as_bool()
    });
    all
}

/// Starts an app and returns its new window, in front, at a fixed size.
pub fn open(command: &mut Command, class: &str) -> Any<(HWND, KillOnDrop)> {
    let before = windows_of_class(class);
    let child = KillOnDrop(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let window = wait_for("app window", 40, || {
        windows_of_class(class).into_iter().find(|w| {
            // SAFETY: handle only.
            !before.contains(w) && unsafe { GetWindowTextLengthW(*w) } > 0
        })
    })?;
    std::thread::sleep(Duration::from_secs(4));
    // SAFETY: handles only.
    unsafe {
        let _ = ShowWindow(window, SW_RESTORE);
        SetWindowPos(window, Some(HWND_TOP), 0, 0, 1440, 900, SWP_SHOWWINDOW)?;
        let _ = SetForegroundWindow(window);
    }
    std::thread::sleep(Duration::from_secs(2));
    Ok((window, child))
}

pub fn private_memory(process: &str) -> f64 {
    let mut total = 0;
    // SAFETY: the snapshot and process handles are closed here; structures carry
    // their own size as the API asks.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return 0.0;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let name = String::from_utf16_lossy(&entry.szExeFile);
            if name.trim_end_matches('\0').eq_ignore_ascii_case(process)
                && let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID)
            {
                let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
                let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                if GetProcessMemoryInfo(handle, (&raw mut memory).cast(), size).is_ok() {
                    total += memory.PrivateUsage;
                }
                let _ = CloseHandle(handle);
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    total as f64 / 1_048_576.0
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn percentile(values: &mut [f64], p: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * p).round() as usize]
}

/// # Safety
/// COM must be initialised on this thread.
pub unsafe fn any_of(uia: &IUIAutomation, kinds: &[UIA_CONTROLTYPE_ID]) -> Result<IUIAutomationCondition> {
    // SAFETY: interfaces live on this thread; the array outlives the call.
    unsafe {
        let conditions = kinds
            .iter()
            .map(|k| {
                uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(k.0))
                    .map(Some)
            })
            .collect::<Result<Vec<_>>>()?;
        uia.CreateOrConditionFromNativeArray(&conditions)
    }
}

/// # Safety
/// COM must be initialised on this thread.
pub unsafe fn cache_request(uia: &IUIAutomation, full: bool) -> Result<IUIAutomationCacheRequest> {
    // SAFETY: interfaces live on this thread.
    unsafe {
        let request = uia.CreateCacheRequest()?;
        for property in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsEnabledPropertyId,
            UIA_RuntimeIdPropertyId,
        ] {
            request.AddProperty(property)?;
        }
        request.SetAutomationElementMode(if full {
            AutomationElementMode_Full
        } else {
            AutomationElementMode_None
        })?;
        Ok(request)
    }
}

/// # Safety
/// COM must be initialised on this thread and the elements need cached values.
unsafe fn count_visible(found: &IUIAutomationElementArray) -> Result<(i32, i32)> {
    // SAFETY: as documented above.
    unsafe {
        let total = found.Length()?;
        let mut visible = 0;
        for i in 0..total {
            let element = found.GetElement(i)?;
            let r = element.CachedBoundingRectangle()?;
            let _ = element.CachedName()?;
            let _ = element.CachedControlType()?;
            if !element.CachedIsOffscreen()?.as_bool() && r.right > r.left && r.bottom > r.top {
                visible += 1;
            }
        }
        Ok((total, visible))
    }
}

/// Counts everything received, and what we would put a label on.
///
/// # Safety
/// COM must be initialised on this thread and the element needs cached values.
unsafe fn tally(element: &IUIAutomationElement, count: &mut (i32, i32)) -> Result<()> {
    // SAFETY: as documented above.
    unsafe {
        let r = element.CachedBoundingRectangle()?;
        count.0 += 1;
        if CLICKABLE.contains(&element.CachedControlType()?) && r.right > r.left && r.bottom > r.top {
            count.1 += 1;
        }
        Ok(())
    }
}

/// # Safety
/// As `walk`.
unsafe fn collect(element: &IUIAutomationElement, rects: &mut Vec<[i32; 5]>) -> Result<()> {
    // SAFETY: as documented above.
    unsafe {
        if let (Ok(r), Ok(kind)) = (element.CachedBoundingRectangle(), element.CachedControlType())
            && CLICKABLE.contains(&kind)
        {
            rects.push([kind.0, r.left, r.top, r.right, r.bottom]);
        }
        if let Ok(children) = element.GetCachedChildren() {
            for i in 0..children.Length()? {
                collect(&children.GetElement(i)?, rects)?;
            }
        }
        Ok(())
    }
}

/// # Safety
/// As `tally`; the element must hold a cached subtree.
unsafe fn walk(element: &IUIAutomationElement, count: &mut (i32, i32)) -> Result<()> {
    // SAFETY: as documented above.
    unsafe {
        let _ = tally(element, count);
        if let Ok(children) = element.GetCachedChildren() {
            for i in 0..children.Length()? {
                walk(&children.GetElement(i)?, count)?;
            }
        }
        Ok(())
    }
}

fn measure(app: &mut App, out: &std::path::Path) -> Any<()> {
    let (window, _child) = open(&mut app.command, app.class)?;
    let memory_before = private_memory(app.process);
    let name = app.name;
    let raw = window.0 as isize;
    println!("\n== {name}");
    let rects_file = out.join(format!("rects-{name}.json"));
    on_uia_thread(move |uia| {
        // SAFETY: this closure runs on the COM-initialised UI Automation thread
        // and nothing it creates leaves it.
        unsafe {
            let window = HWND(raw as _);
            if let Ok(uia2) = uia.cast::<IUIAutomation2>() {
                uia2.SetConnectionTimeout(2000)?;
                uia2.SetTransactionTimeout(10_000)?;
            }
            let clickable = any_of(uia, &CLICKABLE)?;
            let on_screen = uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
            let clickable_on_screen = uia.CreateAndCondition(&clickable, &on_screen)?;
            let control_view = uia.ControlViewCondition()?;
            let light = cache_request(uia, false)?;
            let full = cache_request(uia, true)?;

            // Cold: the first questions this app has ever been asked.
            let started = Instant::now();
            uia.ElementFromHandle(window)?;
            println!("  cold: root in {:.1} ms", ms(started));
            let mut last = (-1, -1);
            let mut stable = 0;
            while started.elapsed() < Duration::from_secs(8) && stable < 10 {
                let one = Instant::now();
                let answer = uia
                    .ElementFromHandle(window)
                    .and_then(|root| root.FindAllBuildCache(TreeScope_Descendants, &clickable, &light))
                    .and_then(|found| count_visible(&found));
                let now = match answer {
                    Ok(count) => count,
                    Err(error) => {
                        println!("  cold: query failed at {:.0} ms: {error}", ms(started));
                        (-1, -1)
                    }
                };
                if now == last {
                    stable += 1;
                } else {
                    stable = 0;
                    println!(
                        "  cold: at {:>6.0} ms {:?} (query {:.0} ms)",
                        ms(started),
                        now,
                        ms(one)
                    );
                }
                last = now;
                std::thread::sleep(Duration::from_millis(40));
            }

            // Warm: strategies, interleaved so drift hits all of them alike.
            let everything = uia.CreateTrueCondition()?;
            let control_on_screen = uia.CreateAndCondition(&control_view, &on_screen)?;
            let few = [UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId];
            let named = [
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_NamePropertyId,
            ];
            let six = [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_RuntimeIdPropertyId,
                UIA_IsOffscreenPropertyId,
            ];
            type Row<'a> = (
                &'a str,
                Option<&'a IUIAutomationCondition>,
                &'a IUIAutomationCondition,
                &'a [UIA_PROPERTY_ID],
                bool,
            );
            let rows: [Row; 13] = [
                (
                    "find clickable+visible, 6 props",
                    Some(&clickable_on_screen),
                    &control_view,
                    &six,
                    false,
                ),
                (
                    "find clickable+visible, 3 props",
                    Some(&clickable_on_screen),
                    &control_view,
                    &named,
                    false,
                ),
                (
                    "find clickable+visible, 3 props, raw",
                    Some(&clickable_on_screen),
                    &everything,
                    &named,
                    false,
                ),
                (
                    "find visible, 3 props",
                    Some(&on_screen),
                    &control_view,
                    &named,
                    false,
                ),
                (
                    "find visible, 3 props, raw",
                    Some(&on_screen),
                    &everything,
                    &named,
                    false,
                ),
                ("tree clickable, 6 props", None, &clickable, &six, false),
                (
                    "tree clickable+visible, 6 props",
                    None,
                    &clickable_on_screen,
                    &six,
                    false,
                ),
                ("tree visible, 2 props", None, &on_screen, &few, false),
                ("tree visible, 3 props", None, &on_screen, &named, false),
                ("tree visible, 6 props", None, &on_screen, &six, false),
                ("tree visible, 6 props, references", None, &on_screen, &six, true),
                (
                    "tree control+visible, 3 props",
                    None,
                    &control_on_screen,
                    &named,
                    false,
                ),
                ("tree control, 6 props", None, &control_view, &six, false),
            ];
            let mut requests = Vec::new();
            for (_, find, filter, props, references) in &rows {
                let request = uia.CreateCacheRequest()?;
                for property in *props {
                    request.AddProperty(*property)?;
                }
                request.SetTreeFilter(*filter)?;
                if find.is_none() {
                    request.SetTreeScope(TreeScope_Subtree)?;
                }
                let mode = if *references {
                    AutomationElementMode_Full
                } else {
                    AutomationElementMode_None
                };
                request.SetAutomationElementMode(mode)?;
                requests.push(request);
            }
            let mut times = vec![Vec::new(); rows.len()];
            let mut remote = vec![Vec::new(); rows.len()];
            let mut counts = vec![(0, 0); rows.len()];
            for _ in 0..12 {
                for (i, (_, find, ..)) in rows.iter().enumerate() {
                    let one = Instant::now();
                    let mut count = (0, 0);
                    let mut read = || -> Result<f64> {
                        let root = uia.ElementFromHandle(window)?;
                        if let Some(condition) = find {
                            let found =
                                root.FindAllBuildCache(TreeScope_Descendants, *condition, &requests[i])?;
                            let waited = ms(one);
                            for k in 0..found.Length()? {
                                tally(&found.GetElement(k)?, &mut count)?;
                            }
                            Ok(waited)
                        } else {
                            let top = root.BuildUpdatedCache(&requests[i])?;
                            let waited = ms(one);
                            walk(&top, &mut count)?;
                            Ok(waited)
                        }
                    };
                    match read() {
                        Ok(waited) => remote[i].push(waited),
                        Err(error) => {
                            println!("  {}: {error} after {:.0} ms", rows[i].0, ms(one));
                            continue;
                        }
                    }
                    times[i].push(ms(one));
                    counts[i] = count;
                }
            }
            for (i, (label, ..)) in rows.iter().enumerate() {
                if times[i].is_empty() {
                    continue;
                }
                println!(
                    "  warm: {label:<38} p50 {:>6.1}  p95 {:>6.1}  (waiting for the app {:>6.1})  {:?}",
                    percentile(&mut times[i], 0.5),
                    percentile(&mut times[i], 0.95),
                    percentile(&mut remote[i], 0.5),
                    counts[i]
                );
            }

            // Rectangles only, for the design work: labels over real elements.
            let top = uia.ElementFromHandle(window)?.BuildUpdatedCache(&requests[7])?;
            let mut rects = Vec::new();
            collect(&top, &mut rects)?;
            let _ = std::fs::write(rects_file, format!("{rects:?}"));

            // The safety check before a click: what is under this point now?
            let root = uia.ElementFromHandle(window)?;
            let found = root.FindAllBuildCache(TreeScope_Descendants, &clickable_on_screen, &full)?;
            let point_request = cache_request(uia, true)?;
            let (mut same, mut inside, mut other, mut failed) = (0, 0, 0, 0);
            let mut hits = Vec::new();
            let mut refresh = Vec::new();
            let walker = uia.ControlViewWalker()?;
            let count = found.Length()?;
            for i in (0..count).step_by((count / 40).max(1) as usize) {
                let element = found.GetElement(i)?;
                let r = element.CachedBoundingRectangle()?;
                let one = Instant::now();
                let _ = element.CurrentBoundingRectangle();
                refresh.push(ms(one));
                let one = Instant::now();
                let point = POINT {
                    x: (r.left + r.right) / 2,
                    y: (r.top + r.bottom) / 2,
                };
                let hit = uia.ElementFromPointBuildCache(point, &point_request);
                hits.push(ms(one));
                let Ok(hit) = hit else {
                    failed += 1;
                    continue;
                };
                if uia.CompareElements(&hit, &element)?.as_bool() {
                    same += 1;
                    continue;
                }
                let mut parent = walker.GetParentElement(&hit).ok();
                let mut found_parent = false;
                for _ in 0..6 {
                    let Some(p) = parent else { break };
                    if uia.CompareElements(&p, &element)?.as_bool() {
                        found_parent = true;
                        break;
                    }
                    parent = walker.GetParentElement(&p).ok();
                }
                if found_parent {
                    inside += 1;
                } else {
                    other += 1;
                    let h = hit.CachedBoundingRectangle()?;
                    println!(
                        "  mismatch: wanted type {} {:?}, hit type {} {:?}",
                        element.CachedControlType()?.0,
                        (r.left, r.top, r.right, r.bottom),
                        hit.CachedControlType()?.0,
                        (h.left, h.top, h.right, h.bottom)
                    );
                }
            }
            if !hits.is_empty() {
                println!(
                    "  hit test: same {same}, inside {inside}, other {other}, failed {failed}; p50 {:.1} p95 {:.1} ms; re-read one rectangle p50 {:.1} p95 {:.1} ms",
                    percentile(&mut hits, 0.5),
                    percentile(&mut hits, 0.95),
                    percentile(&mut refresh, 0.5),
                    percentile(&mut refresh, 0.95)
                );
            }
            Ok(())
        }
    })?;
    save_screen(&out.join(format!("read-{name}.png")))?;
    std::thread::sleep(Duration::from_secs(1));
    println!(
        "  {} private memory: {memory_before:.0} MB before, {:.0} MB after",
        app.process,
        private_memory(app.process)
    );
    // SAFETY: handle only.
    unsafe {
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}
