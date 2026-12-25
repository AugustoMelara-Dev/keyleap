//! One short video of each thing the app does, at the pace of a person. Each
//! one is also a check: if what it shows did not happen, it fails.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use keyleap_core::config::Config;
use keyleap_core::geometry::Rect;
use keyleap_core::name::APP_NAME;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::apps::{self, Opened};
use crate::checks::{DOT, Report, idle, label_of};
use crate::hands::*;
use crate::look::Look;
use crate::spy::{Eyes, Seen};

const SETTINGS: &str = "KeyleapSettings";

/// Records the screen until it goes away.
struct Camera(Child);

impl Camera {
    fn start(path: &Path) -> Result<Self, String> {
        let input = "-y -loglevel error -f gdigrab -framerate 30 -draw_mouse 1 -i desktop";
        let output = "-c:v libx264 -preset ultrafast -crf 20 -pix_fmt yuv420p";
        let child = Command::new("ffmpeg")
            .args(input.split(' '))
            .args(output.split(' '))
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        pause(1200);
        Ok(Self(child))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        pause(800);
        // It closes the file properly only when asked.
        if let Some(mut keys) = self.0.stdin.take() {
            let _ = keys.write_all(b"q");
        }
        let _ = self.0.wait();
    }
}

struct Set<'a> {
    eyes: &'a Eyes,
    out: PathBuf,
}

impl Set<'_> {
    fn film(&self, name: &str) -> Result<Camera, String> {
        Camera::start(&self.out.join(format!("{name}.mp4")))
    }

    fn photo(&self, name: &str) {
        save_screen(&self.out.join(format!("{name}.png")));
    }

    fn ask(&self, keys: &[VIRTUAL_KEY]) -> Result<Seen, String> {
        chord(keys);
        self.read()
    }

    /// Waits for labels, and then as long as a person needs to find theirs.
    fn read(&self) -> Result<Seen, String> {
        self.eyes
            .wait(6000, |s| !s.labels.is_empty())
            .ok_or("no labels")?;
        pause(900);
        Ok(self.eyes.now())
    }

    fn named(&self, seen: &Seen, app: Rect, name: &str) -> Result<String, String> {
        // Ours are called "Size: 150 %": the group comes first. Explorer adds
        // "(pinned)".
        let (group, noted) = (format!("{name}:"), format!("{name} ("));
        let mut all = seen.labels.iter().zip(&seen.names);
        let found = all.find(|((_, place), called)| {
            let called = called.as_str();
            app.contains(place.center())
                && (called == name || called.starts_with(&group) || called.starts_with(&noted))
        });
        found
            .map(|((label, _), _)| label.clone())
            .ok_or_else(|| format!("no label on {name}"))
    }
}

fn slowly(text: &str) {
    for letter in text.chars() {
        type_letters(&letter.to_string());
        pause(260);
    }
}

fn explorer() -> Result<Opened, String> {
    let app = apps::find("explorer").ok_or("no such app")?.open()?;
    // SAFETY: plain values.
    let _ = unsafe { SetWindowPos(app.window, None, 240, 90, 1440, 860, SWP_NOZORDER) };
    pause(800);
    Ok(app)
}

fn click(set: &Set) -> Result<String, String> {
    let app = explorer()?;
    let title = title_of(app.window);
    let _camera = set.film("click")?;
    let seen = set.ask(&[VK_LMENU, DOT])?;
    set.photo("click");
    slowly(&set.named(&seen, app.frame(), "Downloads")?);
    wait(4000, || (title_of(app.window) != title).then_some(())).ok_or("it did not open the folder")?;
    idle(set.eyes)?;
    Ok("opened a folder".into())
}

/// Shift with the last letter. The menu gets its labels by itself.
fn right_click(set: &Set) -> Result<String, String> {
    let app = explorer()?;
    let _camera = set.film("right-click")?;
    let seen = set.ask(&[VK_LMENU, DOT])?;
    let label = set.named(&seen, app.frame(), "AdvancedInstallers")?;
    let (last, first) = (&label[label.len() - 1..], &label[..label.len() - 1]);
    slowly(first);
    down(VK_LSHIFT);
    slowly(last);
    up(VK_LSHIFT);
    pause(300);
    let seen = set.read().map_err(|_| "no labels on the menu")?;
    set.photo("menu");
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    pause(300);
    tap(VK_ESCAPE);
    Ok(format!("{} labels on its menu", seen.labels.len()))
}

/// Everywhere, so also the taskbar, and a right click on our own icon.
fn tray(set: &Set) -> Result<String, String> {
    let _camera = set.film("tray")?;
    let everything = [VK_LMENU, VK_LSHIFT, DOT];
    let screen = Rect::new(0, 0, i32::MAX, i32::MAX);
    let find = |seen: &Seen| {
        let mut all = seen.labels.iter().zip(&seen.names);
        let ours = all.find(|(_, name)| name.as_str().starts_with(APP_NAME));
        ours.map(|((label, _), _)| label.clone())
    };
    let mut seen = set.ask(&everything)?;
    if find(&seen).is_none() {
        // Windows keeps new icons behind an arrow.
        slowly(
            &set.named(&seen, screen, "Show Hidden Icons")
                .or_else(|_| set.named(&seen, screen, "Show hidden icons"))?,
        );
        idle(set.eyes)?;
        pause(900);
        seen = set.ask(&everything)?;
    }
    let label = find(&seen).ok_or("no label on our icon")?;
    set.photo("tray");
    let (first, last) = label.split_at(label.len() - 1);
    slowly(first);
    down(VK_LSHIFT);
    slowly(last);
    up(VK_LSHIFT);
    pause(300);
    let seen = set.read().map_err(|_| "no labels on the menu")?;
    set.photo("tray-menu");
    slowly(&set.named(&seen, screen, "Pause")?);
    idle(set.eyes)?;
    pause(900);
    alt(DOT);
    let paused = set.eyes.wait(1500, |s| s.showing).is_none();
    set.photo("tray-paused");
    if !paused {
        return Err("it did not pause".into());
    }
    Ok("paused from its icon".into())
}

fn search(set: &Set) -> Result<String, String> {
    let app = explorer()?;
    let title = title_of(app.window);
    let _camera = set.film("search")?;
    set.ask(&[VK_LCONTROL, VK_LMENU, VK_F])?;
    slowly("pictu");
    pause(700);
    set.photo("search");
    tap(VK_RETURN);
    wait(4000, || (title_of(app.window) != title).then_some(())).ok_or("it did not open the folder")?;
    idle(set.eyes)?;
    Ok("found by its name".into())
}

fn continuous(set: &Set, fixture: &Fixture) -> Result<String, String> {
    face(fixture.window);
    let _camera = set.film("continuous")?;
    set.ask(&[VK_LMENU, DOT])?;
    tap(VK_TAB);
    for button in [11, 25, 38] {
        let area = fixture.button_rect(button);
        set.eyes
            .wait(4000, |s| s.labels.iter().any(|(_, r)| *r == area))
            .ok_or("no labels")?;
        pause(600);
        slowly(&label_of(&set.eyes.now(), area)?);
        let said = || fixture.said().ends_with(&format!("left {button}")).then_some(());
        wait(2000, said).ok_or("it did not click")?;
    }
    pause(600);
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    Ok("three clicks with one shortcut".into())
}

fn grid(set: &Set, fixture: &Fixture) -> Result<String, String> {
    face(fixture.window);
    let area = fixture.button_rect(27);
    let _camera = set.film("grid")?;
    alt(VK_OEM_COMMA);
    let mut seen = set.eyes.wait(1000, |s| s.showing).ok_or("no grid")?;
    let mut step = 0;
    while seen.showing {
        pause(900);
        set.photo(&format!("grid-{step}"));
        step += 1;
        let (label, cell) = seen
            .labels
            .iter()
            .find(|(_, r)| r.contains(area.center()))
            .cloned()
            .ok_or("no cell there")?;
        slowly(&label);
        let next = |s: &Seen| !s.showing || !s.labels.iter().any(|(_, r)| *r == cell);
        seen = set.eyes.wait(1000, next).ok_or("the grid stopped")?;
        if area.encloses(&cell) && seen.showing {
            pause(500);
            tap(VK_RETURN);
            break;
        }
    }
    wait(1500, || fixture.said().ends_with("left 27").then_some(())).ok_or("it did not click")?;
    idle(set.eyes)?;
    Ok(format!("{step} steps to a button"))
}

fn scroll(set: &Set) -> Result<String, String> {
    let app = explorer()?;
    let _camera = set.film("scroll")?;
    alt(VK_OEM_MINUS);
    let seen = set.eyes.wait(5000, |s| s.showing).ok_or("nothing to scroll")?;
    pause(900);
    set.photo("scroll-panels");
    if seen.scrolling.is_none() {
        let seen = set.eyes.now();
        let largest = seen.labels.iter().max_by_key(|(_, r)| r.area());
        slowly(&largest.ok_or("no panels")?.0);
    }
    let chosen = set.eyes.wait(1500, |s| s.scrolling.is_some());
    let area = chosen.and_then(|s| s.scrolling).ok_or("no panel was chosen")?;
    pause(400);
    set.photo("scroll");
    let before = look();
    for key in [VK_J, VK_J, VK_J, VK_D, VK_D, VK_K] {
        tap(key);
        pause(350);
    }
    let moved = look().difference(&before, area);
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    drop(app);
    if moved < 0.02 {
        return Err("the panel looks the same".into());
    }
    Ok(format!("{:.0} % of the panel changed", moved * 100.0))
}

fn everywhere(set: &Set, fixture: &Fixture) -> Result<String, String> {
    fixture.move_to(1000, 60);
    let app = explorer()?;
    // SAFETY: plain values.
    let _ = unsafe { SetWindowPos(app.window, None, 20, 60, 940, 860, SWP_NOZORDER) };
    pause(500);
    let _camera = set.film("everywhere")?;
    let seen = set.ask(&[VK_LMENU, VK_LSHIFT, DOT])?;
    set.photo("everywhere");
    let area = fixture.button_rect(8);
    slowly(&label_of(&seen, area)?);
    wait(2000, || fixture.said().ends_with("left 8").then_some(())).ok_or("it did not click")?;
    idle(set.eyes)?;
    Ok(format!(
        "{} labels, and a click in the window behind",
        seen.labels.len()
    ))
}

fn settings(arguments: &[&str]) -> Result<(KillOnDrop, HWND), String> {
    let exe = std::env::current_exe()
        .unwrap()
        .with_file_name("keyleap-settings.exe");
    let process = spawn(Command::new(exe).args(arguments));
    let window = wait(8000, || windows(|w| class_of(w) == SETTINGS).first().copied())
        .ok_or("the settings window never showed up")?;
    face(window);
    pause(1200);
    Ok((process, window))
}

fn frame(window: HWND) -> Rect {
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call.
    let _ = unsafe { GetWindowRect(window, &mut rect) };
    Rect::new(rect.left, rect.top, rect.right, rect.bottom)
}

/// What someone sees after installing: three clicks, and it is learnt.
fn first_run(set: &Set) -> Result<String, String> {
    let (_process, window) = settings(&["--welcome"])?;
    let _camera = set.film("first-run")?;
    pause(800);
    set.photo("first-run-0");
    for (i, name) in ["Save", "Send", "Open"].iter().enumerate() {
        let seen = set.ask(&[VK_LMENU, DOT])?;
        if i == 0 {
            set.photo("first-run-labels");
        }
        slowly(&set.named(&seen, frame(window), name)?);
        idle(set.eyes)?;
        pause(900);
        set.photo(&format!("first-run-{}", i + 1));
    }
    let seen = set.ask(&[VK_LMENU, DOT])?;
    slowly(&set.named(&seen, frame(window), "Start using it")?);
    let gone = || windows(|w| class_of(w) == SETTINGS).is_empty().then_some(());
    wait(3000, gone).ok_or("the window is still there")?;
    Ok("three clicks by keyboard and it closed".into())
}

/// Ours, moved with our own labels: a bigger size, and a new shortcut that works.
fn preferences(set: &Set) -> Result<String, String> {
    let (_process, window) = settings(&[])?;
    let _camera = set.film("settings")?;
    let press = |name: &str| -> Result<(), String> {
        let seen = set.ask(&[VK_LMENU, DOT])?;
        slowly(&set.named(&seen, frame(window), name)?);
        idle(set.eyes)?;
        pause(700);
        Ok(())
    };
    let height = |seen: &Seen| seen.places.first().map_or(0, Rect::height);
    let before = height(&set.ask(&[VK_LMENU, DOT])?);
    set.photo("settings-shortcuts");
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    press("Labels")?;
    set.photo("settings-labels");
    press("Size: 150 %")?;
    let seen = set.ask(&[VK_LMENU, DOT])?;
    set.photo("settings-bigger");
    let after = height(&seen);
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    press("Size: 100 %")?;
    press("Programs")?;
    set.photo("settings-programs");
    press("Windows")?;
    set.photo("settings-windows");
    press("Shortcuts")?;
    press("Grid")?;
    set.photo("settings-recording");
    chord(&[VK_LCONTROL, VK_LMENU, VK_H]);
    pause(1200);
    set.photo("settings-recorded");
    chord(&[VK_LCONTROL, VK_LMENU, VK_H]);
    set.eyes
        .wait(1500, |s| s.showing)
        .ok_or("the new shortcut does nothing")?;
    pause(600);
    tap(VK_ESCAPE);
    idle(set.eyes)?;
    keyleap_win::save(&film_config()).map_err(|e| e.to_string())?;
    if after * 2 != before * 3 {
        return Err(format!("labels went from {before} to {after} pixels high"));
    }
    Ok(format!(
        "labels grew from {before} to {after} pixels at once, and a new shortcut works"
    ))
}

/// The same labels in the dark, with high contrast and at 200 %, before and
/// after the first letter.
fn looks(set: &Set, fixture: &Fixture) -> Result<String, String> {
    let half = |name: &str| -> Result<(), String> {
        face(fixture.window);
        let seen = set.ask(&[VK_LMENU, DOT])?;
        let long = seen.labels.iter().find(|(label, _)| label.len() == 2);
        let first = long.ok_or("no label with two letters")?.0[..1].to_owned();
        set.photo(&format!("look-{name}"));
        type_letters(&first);
        pause(300);
        set.photo(&format!("look-{name}-typed"));
        tap(VK_ESCAPE);
        idle(set.eyes)?;
        chord(&[VK_LCONTROL, VK_LMENU, VIRTUAL_KEY(u16::from(b'F'))]);
        pause(500);
        type_letters("button 4");
        pause(500);
        set.photo(&format!("look-{name}-search"));
        tap(VK_ESCAPE);
        idle(set.eyes)?;
        alt(VK_OEM_COMMA);
        pause(500);
        set.photo(&format!("look-{name}-grid"));
        tap(VK_ESCAPE);
        idle(set.eyes)
    };
    for look in [Look::Light, Look::Dark, Look::Contrast] {
        let _back = look.start();
        half(look.name())?;
    }
    // Windows only offers 200 % on a large display, and the runner decides.
    let (scale, _back) = match crate::scale::set(200) {
        Ok(back) => (200, back),
        Err(_) => (175, crate::scale::set(175)?),
    };
    pause(2500);
    half("large")?;
    Ok(format!("light, dark, high contrast and {scale} %"))
}

/// Search has no shortcut until someone picks one.
fn film_config() -> Config {
    Config::parse("shortcut.search = Ctrl+Alt+F")
}

pub fn run(eyes: Eyes) -> bool {
    let out = PathBuf::from(std::env::args().nth(2).unwrap_or("evidence".into()));
    let only = std::env::args().nth(3);
    let _ = std::fs::create_dir_all(&out);
    let set = Set { eyes: &eyes, out };
    keyleap_win::save(&film_config()).expect("the settings were not saved");
    let mut report = Report::default();
    let mut scene = |name: &str, act: &dyn Fn() -> Result<String, String>| {
        if only.as_deref().is_none_or(|wanted| wanted == name) {
            report.check(name, act());
            tap(VK_ESCAPE);
            pause(500);
        }
    };
    scene("first run", &|| first_run(&set));
    scene("settings", &|| preferences(&set));
    scene("click", &|| click(&set));
    scene("right click", &|| right_click(&set));
    scene("search", &|| search(&set));
    scene("scroll", &|| scroll(&set));
    let fixture = Fixture::open();
    pause(800);
    scene("continuous", &|| continuous(&set, &fixture));
    scene("grid", &|| grid(&set, &fixture));
    scene("everywhere", &|| everywhere(&set, &fixture));
    scene("looks", &|| looks(&set, &fixture));
    // Last: it leaves the shortcuts off.
    scene("tray", &|| tray(&set));
    println!("{} films failed", report.failed);
    report.failed == 0
}
