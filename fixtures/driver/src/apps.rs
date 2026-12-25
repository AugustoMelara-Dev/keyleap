//! The apps of the matrix: how to start each one so that it always looks the
//! same, with nothing asking questions on top.

use std::path::{Path, PathBuf};
use std::process::Command;

use tagleap_core::geometry::Rect;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::expected::{Expected, Said};
use crate::hands::*;

pub struct App {
    pub name: &'static str,
    /// Nothing to start for the taskbar.
    command: Option<Command>,
    /// Of its window. Ours are known by their title instead.
    class: &'static str,
    /// What should get a label, for the ones we wrote.
    pub list: Option<PathBuf>,
    /// There is something to scroll.
    pub scrolls: bool,
    /// A right click in the middle opens a menu.
    pub has_menu: bool,
}

/// Where the test apps are: next to this program, or in the repository.
fn folder(name: &str) -> PathBuf {
    let ours = std::env::current_exe().unwrap().with_file_name(name);
    if ours.exists() {
        return ours;
    }
    std::env::current_dir().unwrap().join("fixtures").join(name)
}

/// A clean home for an app, so that it does not remember anything.
fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("matrix-{name}"));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn address(page: &str) -> String {
    let path = folder("web").join(page).display().to_string();
    format!("file:///{}", path.replace('\\', "/"))
}

fn chromium(exe: &str, name: &str, page: &str) -> Command {
    let mut command = Command::new(exe);
    command
        .arg(format!("--user-data-dir={}", home(name).display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-features=msEdgeSidebarV2",
            "--new-window",
        ])
        .arg(address(page));
    command
}

fn firefox(name: &str, page: &str) -> Command {
    let home = home(name);
    let quiet = [
        ("termsofuse.bypassNotification", true),
        ("browser.aboutwelcome.enabled", false),
        (
            "datareporting.policy.dataSubmissionPolicyBypassNotification",
            true,
        ),
        ("browser.shell.checkDefaultBrowser", false),
    ];
    let lines = quiet.map(|(key, value)| format!("user_pref(\"{key}\", {value});\n"));
    std::fs::write(home.join("user.js"), lines.concat()).unwrap();
    let mut command = Command::new(r"C:\Program Files\Mozilla Firefox\firefox.exe");
    command
        .args(["-no-remote", "-profile"])
        .arg(home)
        .arg(address(page));
    command
}

/// Enough lines to scroll, in Notepad and in VS Code.
fn long_text() -> PathBuf {
    let path = home("text").join("lines.txt");
    // Each one different, so that a photo tells whether it moved.
    let line = |i: usize| format!("{i} {}\r\n", "words and ".repeat(i * 7 % 23 + 1));
    let lines: String = (1..=400).map(line).collect();
    std::fs::write(&path, lines).unwrap();
    path
}

fn vscode() -> Command {
    // The runner does not have it. The workflow says where it left it.
    let mut command = Command::new(std::env::var("CODE_EXE").unwrap_or("Code.exe".into()));
    let text = long_text();
    command
        .arg(format!("--user-data-dir={}", home("vscode").display()))
        .args([
            "--disable-workspace-trust",
            "--skip-welcome",
            "--skip-release-notes",
            "--new-window",
        ])
        .args([text.parent().unwrap(), &text]);
    command
}

const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";

/// Its window on a folder.
pub fn explorer_at(folder: &str) -> App {
    let mut command = Command::new("explorer.exe");
    command.arg(folder);
    App {
        name: "explorer",
        command: Some(command),
        class: "CabinetWClass",
        list: None,
        scrolls: true,
        has_menu: true,
    }
}

pub fn find(name: &str) -> Option<App> {
    let ours = |name: &'static str| {
        let folder = folder(name);
        App {
            name,
            command: Some(Command::new(folder.join(format!("fixture-{name}.exe")))),
            class: "",
            list: Some(folder.join("expected.txt")),
            scrolls: true,
            has_menu: false,
        }
    };
    let page = |name, command| App {
        name,
        command: Some(command),
        class: "",
        list: Some(folder("web").join("expected.txt")),
        scrolls: true,
        has_menu: false,
    };
    let real = |name, command, class| App {
        name,
        command: Some(command),
        class,
        list: None,
        scrolls: true,
        has_menu: true,
    };
    let with = |exe: &str, arguments: &[&str]| {
        let mut command = Command::new(exe);
        command.args(arguments);
        command
    };
    Some(match name {
        "winforms" => ours("winforms"),
        "wpf" => ours("wpf"),
        "winui" => ours("winui"),
        "edge" => page("edge", chromium(EDGE, "edge", "index.html")),
        "chrome" => page("chrome", chromium(CHROME, "chrome", "index.html")),
        "firefox" => page("firefox", firefox("firefox", "index.html")),
        "edge-changes" => page("edge-changes", chromium(EDGE, "edge-changes", "changes.html")),
        "chrome-changes" => page(
            "chrome-changes",
            chromium(CHROME, "chrome-changes", "changes.html"),
        ),
        "firefox-changes" => page("firefox-changes", firefox("firefox-changes", "changes.html")),
        "edge-links" => real(
            "edge-links",
            chromium(EDGE, "edge-links", "links.html"),
            "Chrome_WidgetWin_1",
        ),
        "chrome-links" => real(
            "chrome-links",
            chromium(CHROME, "chrome-links", "links.html"),
            "Chrome_WidgetWin_1",
        ),
        "firefox-links" => real(
            "firefox-links",
            firefox("firefox-links", "links.html"),
            "MozillaWindowClass",
        ),
        "explorer" => explorer_at(r"C:\Windows\System32"),
        "notepad" => real(
            "notepad",
            with("notepad.exe", &[&long_text().display().to_string()]),
            "Notepad",
        ),
        "vscode" => real("vscode", vscode(), "Chrome_WidgetWin_1"),
        "terminal" => App {
            scrolls: false,
            // There, a right click pastes.
            has_menu: false,
            ..real(
                "terminal",
                with("wt.exe", &["--window", "new", "cmd.exe"]),
                "CASCADIA_HOSTING_WINDOW_CLASS",
            )
        },
        "taskbar" => App {
            name: "taskbar",
            command: None,
            class: "Shell_TrayWnd",
            list: None,
            scrolls: false,
            has_menu: false,
        },
        _ => return None,
    })
}

/// An app on screen. It closes when this goes away.
pub struct Opened {
    pub window: HWND,
    process: Option<KillOnDrop>,
}

impl App {
    pub fn is_ours(&self) -> bool {
        self.list.is_some()
    }

    /// Around a page there are buttons that are not ours.
    pub fn is_browser(&self) -> bool {
        self.list
            .as_ref()
            .is_some_and(|list| list.parent().is_some_and(|f| f.ends_with("web")))
    }

    pub fn is_taskbar(&self) -> bool {
        self.command.is_none()
    }

    pub fn expected(&self) -> Result<Option<Expected>, String> {
        let read = |path: &PathBuf| {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Expected::parse(&text)
        };
        self.list.as_ref().map(read).transpose()
    }

    fn is_mine(&self, window: HWND) -> bool {
        let title = title_of(window);
        if self.class.is_empty() {
            Said::parse(&title).is_some()
        } else {
            class_of(window) == self.class && (self.is_taskbar() || !title.is_empty())
        }
    }

    /// Starts it and waits until it is in front and still.
    pub fn open(&mut self) -> Result<Opened, String> {
        let before = windows(|window| self.is_mine(window));
        let Some(command) = &mut self.command else {
            let window = before.first().ok_or("there is no taskbar")?;
            return Ok(Opened {
                window: *window,
                process: None,
            });
        };
        let program = Path::new(command.get_program()).display().to_string();
        let process = try_spawn(command).map_err(|e| format!("{program}: {e}"))?;
        let find = || {
            let new = windows(|window| self.is_mine(window)).into_iter();
            new.filter(|window| !before.contains(window)).last()
        };
        let window = wait(60_000, find).ok_or("its window never showed up")?;
        let opened = Opened {
            window,
            process: Some(process),
        };
        // Browsers and editors keep moving things around as they start.
        let native = self.class.is_empty() && program.contains("fixture-");
        pause(if native { 1000 } else { 4000 });
        if !native {
            // SAFETY: plain values.
            let _ = unsafe {
                let _ = ShowWindow(window, SW_RESTORE);
                SetWindowPos(window, Some(HWND_TOP), 0, 0, 1440, 900, SWP_SHOWWINDOW)
            };
        }
        if !face(window) {
            // Firefox asks to be pinned to the taskbar, over everything.
            crate::outside::answer("No, thanks");
            pause(1000);
        }
        if !face(window) {
            return Err("it does not stay in front".into());
        }
        pause(1500);
        Ok(opened)
    }
}

impl Opened {
    pub fn frame(&self) -> Rect {
        let mut rect = RECT::default();
        // SAFETY: `rect` outlives the call.
        let _ = unsafe { GetWindowRect(self.window, &mut rect) };
        Rect::new(rect.left, rect.top, rect.right, rect.bottom)
    }

    /// The part of a window that the app draws, without title bar or borders.
    pub fn client(&self) -> Rect {
        let (mut rect, mut corner) = (RECT::default(), POINT::default());
        // SAFETY: both outlive the calls.
        unsafe {
            let _ = GetClientRect(self.window, &mut rect);
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(self.window, &mut corner);
        }
        Rect::sized(corner.x, corner.y, rect.right, rect.bottom)
    }

    pub fn said(&self) -> Said {
        Said::parse(&title_of(self.window)).unwrap_or_default()
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        if self.process.is_none() {
            return;
        }
        // Some programs hand their window to another process: ask the window.
        // SAFETY: plain values; a window that is gone only fails.
        let _ = unsafe { PostMessageW(Some(self.window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        let gone = || {
            // SAFETY: a handle only.
            let alive = unsafe { IsWindow(Some(self.window)) }.as_bool();
            (!alive).then_some(())
        };
        wait(5000, gone);
    }
}
