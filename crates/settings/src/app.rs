//! Joins the state with Windows.

use std::path::PathBuf;

use keyleap_core::config::{Config, Shortcut};
use keyleap_core::geometry::Rect;
use keyleap_core::raster::Canvas;
use keyleap_win::ui::{self, Pressed, TitleBar, Window, Wish};
use keyleap_win::{ResidentStatus, high_contrast, language, load, prefers_dark, resident_status, save};

use crate::copy;
use crate::pages;
use crate::state::{Effect, Resident, State, System};
use crate::view::{Control, Role, Touch};

const RESIDENT: &str = "keyleap.exe";
/// The resident reads the file as soon as it hears about it.
const SOON: u32 = 200;
/// How often the first run asks how the resident is.
const PULSE: u32 = 500;

struct App {
    state: State,
    wishes: Vec<Wish>,
    /// The resident just got news: ask it how that went.
    asking: bool,
    /// The file on disk says there are no shortcuts, for an instant.
    lent: bool,
}

fn system() -> System {
    System {
        language: language(),
        dark: prefers_dark(),
        contrast: high_contrast(),
        starts_with_windows: keyleap_win::starts_with_windows(),
        keyboard: ui::letter_rows(),
        signs: ui::key_sign,
    }
}

fn resident_path() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(RESIDENT))
}

/// Writes the file without telling the resident.
fn write_quietly(config: &Config) {
    if let Some(path) = keyleap_win::settings_file() {
        let draft = path.with_extension("new");
        if std::fs::write(&draft, config.to_string()).is_ok() {
            let _ = std::fs::rename(draft, path);
        }
    }
}

impl App {
    fn ask(&mut self) {
        self.state.set_resident(match resident_status() {
            ResidentStatus::NotRunning => Resident::NotRunning,
            ResidentStatus::Paused => Resident::Paused,
            ResidentStatus::Running { taken } => Resident::Running { taken },
        });
    }

    fn act(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Save => {
                    self.state.unsaved = save(&self.state.config).is_err();
                    self.lent = false;
                    self.asking = true;
                }
                Effect::LendShortcuts => {
                    // The resident has no way to be asked for this, so it reads
                    // a file without shortcuts, and the good one is back in its
                    // place at once: it survives whatever happens to us.
                    let without = Config {
                        shortcuts: Default::default(),
                        ..self.state.config.clone()
                    };
                    let _ = save(&without);
                    self.lent = true;
                }
                Effect::LookForPrograms => self.state.set_programs(keyleap_win::programs_with_windows()),
                Effect::StartWithWindows(on) => {
                    if let Some(path) = resident_path() {
                        keyleap_win::set_starts_with_windows(on, &path);
                    }
                    self.state.system.starts_with_windows = keyleap_win::starts_with_windows();
                }
                Effect::StartResident => {
                    let _ = keyleap_win::start_ours(RESIDENT, &[]);
                }
                Effect::Focus(id) => self.wishes.push(Wish::Focus(id.code())),
                Effect::Say(text) => self.wishes.push(Wish::Say(text)),
                Effect::Close => self.wishes.push(Wish::Close),
            }
        }
    }

    fn give_back(&mut self) {
        let effects = self.state.stop_recording();
        self.act(effects);
    }

    fn controls(&self) -> Vec<Control> {
        pages::controls(&self.state)
    }
}

impl Drop for App {
    /// Closed while it was waiting for a shortcut.
    fn drop(&mut self) {
        self.give_back();
    }
}

impl Window for App {
    fn title(&self) -> String {
        copy::title(self.state.tongue(), self.state.welcome.is_some())
    }

    fn size(&self) -> (i32, i32) {
        pages::SIZE
    }

    fn title_bar(&self) -> TitleBar {
        TitleBar {
            dark: self.state.system.dark && self.state.system.contrast.is_none(),
            color: self
                .state
                .system
                .contrast
                .is_none()
                .then_some(self.state.colors().background),
        }
    }

    fn controls(&self, scale: i32) -> Vec<ui::Control> {
        let convert = |c: Control| ui::Control {
            id: c.id.code(),
            role: match c.role {
                Role::Button => ui::Role::Button,
                Role::Check => ui::Role::Check,
                Role::Radio => ui::Role::Radio,
                Role::Text => ui::Role::Text,
            },
            place: c.pixels(scale),
            name: c.name,
            checked: c.checked,
            enabled: c.enabled,
            first: c.first,
            stop: c.stop,
        };
        self.controls().into_iter().map(convert).collect()
    }

    fn draw(&self, canvas: &mut Canvas<'_>, scale: i32) {
        pages::draw(&self.state, &self.state.colors(), scale, canvas);
    }

    fn draw_control(&self, canvas: &mut Canvas<'_>, id: u16, touch: ui::Touch, scale: i32) {
        let colors = self.state.colors();
        let touch = Touch {
            focus: touch.focus,
            hover: touch.hover,
            pressed: touch.pressed,
            mnemonics: touch.mnemonics,
        };
        match self.controls().iter().find(|c| c.id.code() == id) {
            Some(control) => pages::draw_control(&self.state, &colors, scale, control, touch, canvas),
            // On its way out.
            None => canvas.fill_rect(Rect::new(0, 0, canvas.width, canvas.height), colors.background),
        }
    }

    fn clicked(&mut self, id: u16, by_hand: bool) {
        if let Some(control) = self.controls().into_iter().find(|c| c.id.code() == id) {
            // Arrows land on what is already chosen when the window opens.
            if control.role == Role::Radio && control.checked && self.state.recording.is_none() {
                return;
            }
            let effects = self.state.clicked(control.id, by_hand);
            self.act(effects);
        }
    }

    fn wants_keys(&self) -> bool {
        self.state.recording.is_some()
    }

    fn key(&mut self, pressed: Pressed) {
        let effects = self.state.key(Shortcut {
            ctrl: pressed.ctrl,
            alt: pressed.alt,
            shift: pressed.shift,
            win: pressed.win,
            key: pressed.key,
        });
        self.act(effects);
    }

    fn escape(&mut self) {
        // In the first run Esc takes the labels away: one too many must not
        // close the window.
        if self.state.welcome.is_none() {
            self.wishes.push(Wish::Close);
        }
    }

    fn activated(&mut self, active: bool) {
        if active {
            self.asking = true;
            self.act(vec![Effect::LookForPrograms]);
        } else {
            self.give_back();
        }
    }

    fn look_changed(&mut self) {
        self.state.system = system();
    }

    fn wait(&self) -> Option<u32> {
        if self.lent || self.asking {
            Some(SOON)
        } else {
            self.state.welcome.is_some().then_some(PULSE)
        }
    }

    fn tick(&mut self) {
        if std::mem::take(&mut self.lent) {
            write_quietly(&self.state.config);
        }
        self.asking = false;
        self.ask();
    }

    fn wishes(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.wishes)
    }
}

pub fn run(first_run: bool) -> Result<(), Box<dyn std::error::Error>> {
    if ui::bring_to_front() {
        return Ok(());
    }
    let mut app = App {
        state: State::new(load(), system(), first_run),
        wishes: Vec::new(),
        asking: false,
        lent: false,
    };
    if first_run {
        app.act(vec![Effect::Save]);
    }
    app.ask();
    if app.state.resident == Resident::NotRunning {
        app.act(vec![Effect::StartResident]);
    }
    ui::run(Box::new(app))?;
    Ok(())
}
