//! The resident process: joins the core with Windows and waits.

use tagleap_core::config::{ACTIVATIONS, Config, Theme};
use tagleap_core::front::Front;
use tagleap_core::paint::{DARK, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, LIGHT, Mark};
use tagleap_core::session::{Event, Settings, View};
use tagleap_core::words::{self, MenuItem, Tongue};
use tagleap_win::ui::key_sign;
use tagleap_win::{
    Desktop, Host, Look, SHOWING, high_contrast, is_lesson_in_front, is_the_only_one, language, load, now,
    prefers_dark, program_in_front, quit, screen_under_foreground, screens, start_ours, taskbar_is_dark,
};

pub struct Resident {
    config: Config,
    front: Front<Desktop>,
    /// From the tray menu.
    paused: bool,
    /// An excluded program is in front.
    resting: bool,
    /// The window in front is our first run.
    learning: bool,
    /// Shortcuts another program keeps, by their place in the list.
    taken: Vec<usize>,
}

fn settings(config: &Config) -> Settings {
    Settings {
        alphabet: config.alphabet.clone(),
        label_height: LABEL_HEIGHT,
        label_padding: LABEL_PADDING,
        letter_width: LETTER_WIDTH,
    }
}

/// Labels are what the first run teaches: they have to be the first thing seen.
const LESSON_SIZE: i32 = 160;

fn look(config: &Config, learning: bool) -> Look {
    let dark_labels = match config.theme {
        Theme::Dark => true,
        Theme::Light => false,
        // The opposite of the apps, so that labels stand out.
        Theme::Auto => !prefers_dark(),
    };
    Look {
        screens: screens(if learning {
            config.size.max(LESSON_SIZE)
        } else {
            config.size
        }),
        palette: high_contrast().unwrap_or(if dark_labels { DARK } else { LIGHT }),
        tongue: Tongue::choose(config.language, &language()),
    }
}

impl Resident {
    pub fn new(config: Config) -> Result<Self, Box<dyn std::error::Error>> {
        let desktop = Desktop::new(look(&config, is_lesson_in_front()))?;
        let screens = desktop.screens().to_vec();
        let front = Front::new(settings(&config), screens, desktop);
        let mut resident = Resident {
            config,
            front,
            paused: false,
            resting: false,
            learning: is_lesson_in_front(),
            taken: Vec::new(),
        };
        resident.resting = resident.has_to_rest();
        resident.apply_shortcuts();
        Ok(resident)
    }

    pub fn front(&self) -> &Front<Desktop> {
        &self.front
    }

    /// Follows a change in the settings, the theme or the monitors.
    fn refresh(&mut self) {
        let look = look(&self.config, self.learning);
        self.front.configure(settings(&self.config), look.screens.clone());
        self.front.platform.set_look(look);
        self.show_state();
    }

    /// Asks Windows for the shortcuts, or gives them back while there is a
    /// reason not to have them.
    fn apply_shortcuts(&mut self) {
        let wanted: &[_] = if self.paused || self.resting {
            &[]
        } else {
            &self.config.shortcuts
        };
        self.taken = self.front.platform.set_shortcuts(wanted);
        self.front.set_shortcuts(wanted);
        self.show_state();
    }

    fn show_state(&mut self) {
        let mark = match (self.paused, self.taken.is_empty()) {
            (true, _) => Mark::Paused,
            (_, true) => Mark::On,
            (_, false) => Mark::Problem,
        };
        let names = self.taken.iter().filter_map(|&i| self.config.shortcuts[i]);
        let tongue = self.tongue();
        let names = names.map(|s| words::key_names(s, tongue, key_sign).join("+"));
        let tip = words::tray(tongue, self.paused, &names.collect::<Vec<String>>());
        // The opposite of the taskbar, so that it stands out.
        let palette = high_contrast().unwrap_or(if taskbar_is_dark() { LIGHT } else { DARK });
        self.front.platform.show_in_tray(mark, palette, tip);
    }

    /// Programs where the person wants us out of the way.
    fn has_to_rest(&self) -> bool {
        !self.config.excluded.is_empty()
            && program_in_front().is_some_and(|name| self.config.excluded.contains(&name))
    }

    fn tongue(&self) -> Tongue {
        Tongue::choose(self.config.language, &language())
    }
}

impl Host for Resident {
    fn shortcut(&mut self, index: usize) {
        if let Some(&(_, what)) = ACTIVATIONS.get(index) {
            let screen = screen_under_foreground();
            self.front.activate(now(), what, screen);
        }
    }

    fn event(&mut self, event: Event) {
        self.front.handle(now(), event);
    }

    fn key(&mut self, key: u32, scan: u32, up: bool) -> bool {
        if up {
            self.front.key_up(now(), key)
        } else {
            self.front.key_down(now(), key, scan)
        }
    }

    fn deadline(&self) -> Option<u64> {
        self.front.deadline()
    }

    fn foreground_changed(&mut self) {
        let resting = self.has_to_rest();
        self.front.foreground_changed(now(), resting);
        let learning = is_lesson_in_front();
        if learning != self.learning {
            self.learning = learning;
            self.refresh();
        }
        if resting != self.resting {
            self.resting = resting;
            self.apply_shortcuts();
        }
    }

    fn message_over(&mut self) {
        self.front.platform.end_message();
    }

    fn display_changed(&mut self) {
        self.front.handle(now(), Event::ScreenChanged);
        self.refresh();
    }

    fn desktop_switched(&mut self) {
        self.front.lose_track(now());
    }

    fn reload(&mut self) {
        self.front.handle(now(), Event::Stop);
        // One that cannot be read changes nothing.
        if let Ok(saved) = load() {
            self.config = saved.unwrap_or_default();
        }
        self.resting = self.has_to_rest();
        self.refresh();
        self.apply_shortcuts();
    }

    fn lend(&mut self) {
        self.front.handle(now(), Event::Stop);
        self.resting = true;
        self.apply_shortcuts();
    }

    fn status(&self) -> u32 {
        if self.paused {
            return 1;
        }
        let showing = !matches!(self.front.view(), View::Nothing);
        let first = if showing { SHOWING } else { 0 };
        self.taken.iter().fold(first, |bits, i| bits | 2 << i)
    }

    fn menu(&self) -> Vec<(MenuItem, &'static str)> {
        let pause = if self.paused {
            MenuItem::Resume
        } else {
            MenuItem::Pause
        };
        [pause, MenuItem::Settings, MenuItem::Exit]
            .map(|item| (item, words::menu(self.tongue(), item)))
            .into()
    }

    fn chosen(&mut self, item: MenuItem) {
        self.front.handle(now(), Event::Stop);
        match item {
            MenuItem::Pause | MenuItem::Resume => {
                self.paused = item == MenuItem::Pause;
                self.apply_shortcuts();
            }
            MenuItem::Settings => open_settings(&[]),
            MenuItem::Exit => quit(),
        }
    }

    fn taskbar_restarted(&mut self) {
        self.show_state();
    }
}

fn open_settings(arguments: &[&str]) {
    let _ = start_ours("tagleap-settings.exe", arguments);
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    if !is_the_only_one() {
        // Opening the app again is how people look for its window.
        open_settings(&[]);
        return Ok(());
    }
    let saved = load();
    // Whoever has a file, even a broken one, has been here before.
    let welcomed = !matches!(&saved, Ok(saved) if !saved.as_ref().is_some_and(|c| c.welcomed));
    let config = saved.ok().flatten().unwrap_or_default();
    let resident = Resident::new(config)?;
    if !welcomed {
        open_settings(&["--welcome"]);
    }
    tagleap_win::run(Box::new(resident));
    Ok(())
}
