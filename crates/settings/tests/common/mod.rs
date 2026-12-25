//! Every state the window can be in, and how to draw one without Windows.
#![allow(dead_code)]

use tagleap_core::config::{Config, Language, Shortcut, Theme};
use tagleap_core::geometry::Rect;
use tagleap_core::paint::Palette;
use tagleap_core::raster::{Canvas, Color, Icon};
use tagleap_settings::colors::Colors;
use tagleap_settings::pages;
use tagleap_settings::state::{Note, Resident, State, System};
use tagleap_settings::view::{Control, SECTIONS, Section, Touch};

/// The usual ones, and two that come out when the window has to shrink to fit.
pub const SCALES: [i32; 6] = [83, 100, 125, 150, 174, 200];
pub const TONGUES: [&str; 2] = ["en-US", "es-HN"];

/// The colours of the "Night sky" and "Desert" themes of Windows, roughly.
pub fn contrast_palette(dark: bool) -> Palette {
    let (text, window) = if dark { (0xFFFFFF, 0) } else { (0, 0xFFFFFF) };
    Palette {
        line: Color(text),
        plate: Color(window),
        letter: Color(text),
        typed: Color(0x3FF23F),
        accent: Color(if dark { 0x1AEBFF } else { 0x37006E }),
        on_accent: Color(window),
        line_width: 2,
    }
}

pub fn system(language: &str) -> System {
    System {
        language: language.to_owned(),
        dark: false,
        contrast: None,
        starts_with_windows: false,
        keyboard: ["qwertyuiop", "asdfghjkl", "zxcvbnm"].map(str::to_owned),
        signs: |key| (key == 0xBA).then_some('Ñ'),
        // On a Spanish keyboard AltGr + Q types @.
        types_with_alt_gr: |key, _| key == u32::from('Q'),
    }
}

pub fn state(language: &str) -> State {
    let mut state = State::new(Config::default(), system(language), false);
    state.resident = Resident::Running { taken: 0 };
    state
}

pub fn shortcut(text: &str) -> Option<Shortcut> {
    Some(Shortcut::parse(text).expect(text))
}

fn on(language: &str, section: Section, change: impl FnOnce(&mut State)) -> State {
    let mut state = state(language);
    state.section = section;
    change(&mut state);
    state
}

fn welcome(language: &str, change: impl FnOnce(&mut State)) -> State {
    let mut state = State::new(Config::default(), system(language), true);
    state.resident = Resident::Running { taken: 0 };
    change(&mut state);
    state
}

pub fn all(language: &str) -> Vec<(&'static str, State)> {
    use Section::{Labels, Programs, Shortcuts, Windows};
    let programs = |count: usize| (0..count).map(|i| format!("program{i}.exe")).collect::<Vec<_>>();
    let done = |count: usize| {
        move |s: &mut State| {
            let welcome = s.welcome.as_mut().unwrap();
            welcome.done.iter_mut().take(count).for_each(|d| *d = true);
        }
    };
    let mut all = vec![
        ("shortcuts", on(language, Shortcuts, |_| {})),
        (
            "shortcuts-recording",
            on(language, Shortcuts, |s| {
                s.recording = Some(1);
                s.note = Some((1, Note::NeedsModifier));
            }),
        ),
        (
            "shortcuts-waiting",
            on(language, Shortcuts, |s| s.recording = Some(4)),
        ),
        (
            "shortcuts-problems",
            on(language, Shortcuts, |s| {
                s.note = Some((3, Note::Reserved));
                s.resident = Resident::Running { taken: 0b10011 };
            }),
        ),
        (
            "shortcuts-long",
            on(language, Shortcuts, |s| {
                s.config.shortcuts = [
                    shortcut("Ctrl+Alt+Shift+Win+CapsLock"),
                    shortcut("Ctrl+Alt+Shift+Win+PageDown"),
                    shortcut("Ctrl+Shift+Space"),
                    shortcut("Alt+#BA"),
                    shortcut("F8"),
                ];
            }),
        ),
        ("shortcuts-unsaved", on(language, Shortcuts, |s| s.unsaved = true)),
        ("labels", on(language, Labels, |_| {})),
        (
            "labels-large",
            on(language, Labels, |s| {
                s.config.size = 200;
                s.config.theme = Theme::Light;
            }),
        ),
        (
            "labels-few",
            on(language, Labels, |s| {
                s.config.size = 80;
                s.config.alphabet = "wmq".into();
                s.config.theme = Theme::Dark;
                s.too_few = true;
            }),
        ),
        (
            "labels-custom",
            on(language, Labels, |s| {
                s.config.size = 110;
                s.config.alphabet = ('a'..='z').collect();
            }),
        ),
        (
            "programs",
            on(language, Programs, |s| {
                s.config.excluded = vec!["code.exe".into(), "blender.exe".into()];
                let open = [
                    ("explorer.exe", "Windows Explorer"),
                    ("msedge.exe", "Microsoft Edge"),
                    ("code.exe", "Visual Studio Code"),
                    ("slack.exe", "Slack"),
                    ("spotify.exe", "Spotify"),
                ];
                s.set_programs(
                    open.map(|(file, title)| (file.to_owned(), title.to_owned()))
                        .to_vec(),
                );
                // Any drawing does: a disc, clear around it.
                for (i, (file, _)) in open.into_iter().enumerate() {
                    let color = [0x2F6FD0, 0x1E9E8A, 0, 0x7A3FA0, 0x2E9E4F][i];
                    let solid = |at: i32| (at / 48 - 24).pow(2) + (at % 48 - 24).pow(2) < 22 * 22;
                    let pixels = (0..48 * 48).map(|at| if solid(at) { 0xFF00_0000 | color } else { 0 });
                    if color != 0 {
                        let icon = Icon {
                            side: 48,
                            pixels: pixels.collect(),
                        };
                        s.icons.insert(file.to_owned(), icon);
                    }
                }
            }),
        ),
        ("programs-empty", on(language, Programs, |_| {})),
        (
            "programs-many",
            on(language, Programs, |s| {
                s.config.excluded = vec![format!("{}.exe", "wide name ".repeat(20))];
                s.set_programs(
                    programs(24)
                        .into_iter()
                        .map(|file| (file, String::new()))
                        .collect(),
                );
            }),
        ),
        ("windows", on(language, Windows, |_| {})),
        (
            "windows-on",
            on(language, Windows, |s| {
                s.system.starts_with_windows = true;
                s.config.language = if language.starts_with("es") {
                    Language::Spanish
                } else {
                    Language::English
                };
            }),
        ),
        ("welcome-0", welcome(language, |_| {})),
        ("welcome-labels", welcome(language, |s| s.showing = true)),
        ("welcome-1", welcome(language, done(1))),
        ("welcome-2", welcome(language, done(2))),
        ("welcome-3", welcome(language, done(3))),
        (
            "welcome-hand",
            welcome(language, |s| s.welcome.as_mut().unwrap().by_hand = true),
        ),
        (
            "welcome-starting",
            welcome(language, |s| s.resident = Resident::NotRunning),
        ),
        (
            "welcome-stopped",
            welcome(language, |s| {
                s.resident = Resident::NotRunning;
                s.welcome.as_mut().unwrap().waited = 99;
            }),
        ),
        (
            "welcome-paused",
            welcome(language, |s| s.resident = Resident::Paused),
        ),
        (
            "welcome-taken",
            welcome(language, |s| s.resident = Resident::Running { taken: 1 }),
        ),
        (
            "welcome-taken-long",
            welcome(language, |s| {
                s.resident = Resident::Running { taken: 1 };
                s.config.shortcuts[0] = shortcut("F8");
            }),
        ),
        (
            "welcome-long",
            welcome(language, |s| {
                s.resident = Resident::Running { taken: 1 };
                s.config.shortcuts[0] = shortcut("Ctrl+Alt+Shift+Win+CapsLock");
            }),
        ),
    ];
    assert_eq!(SECTIONS.len(), 4, "every section has to be above");
    for (name, state) in &mut all {
        if name.ends_with("-many") {
            state.program_page = 1;
        }
    }
    all
}

pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

impl Picture {
    pub fn new(width: i32, height: i32) -> Self {
        let pixels = vec![0; (width * height) as usize];
        Picture {
            width,
            height,
            pixels,
        }
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        Canvas {
            width: self.width,
            height: self.height,
            pixels: &mut self.pixels,
        }
    }

    pub fn at(&self, x: i32, y: i32) -> u32 {
        self.pixels[(y * self.width + x) as usize] & 0xFF_FFFF
    }

    fn put(&mut self, other: &Picture, place: Rect) {
        for y in 0..other.height {
            for x in 0..other.width {
                let pixel = other.pixels[(y * other.width + x) as usize];
                self.pixels[((y + place.top) * self.width + x + place.left) as usize] = pixel;
            }
        }
    }
}

pub fn background(state: &State, colors: &Colors, scale: i32) -> Picture {
    let (width, height) = pages::SIZE;
    let mut picture = Picture::new(width * scale / 100, height * scale / 100);
    pages::draw(state, colors, scale, &mut picture.canvas());
    picture
}

pub fn control(state: &State, colors: &Colors, scale: i32, control: &Control, touch: Touch) -> Picture {
    let place = control.pixels(scale);
    let mut picture = Picture::new(place.width(), place.height());
    pages::draw_control(state, colors, scale, control, touch, &mut picture.canvas());
    picture
}

/// The whole window as Windows would put it together.
pub fn window(state: &State, scale: i32, focus: Option<usize>) -> Picture {
    let colors = state.colors();
    let mut picture = background(state, &colors, scale);
    for (i, c) in pages::controls(state).iter().enumerate() {
        let touch = Touch {
            focus: focus == Some(i),
            mnemonics: focus.is_some(),
            ..Touch::default()
        };
        picture.put(&control(state, &colors, scale, c, touch), c.pixels(scale));
    }
    picture
}
