//! The resident process: joins the core with Windows and waits.

use keyleap_core::config::{ACTIVATIONS, Config, Theme};
use keyleap_core::front::Front;
use keyleap_core::paint::{DARK, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, LIGHT};
use keyleap_core::session::{Event, Settings};
use keyleap_core::words::Tongue;
use keyleap_win::{
    Desktop, Host, Look, high_contrast, language, now, prefers_dark, screen_under_foreground, screens,
};

pub struct Resident {
    config: Config,
    front: Front<Desktop>,
}

fn settings(config: &Config) -> Settings {
    Settings {
        alphabet: config.alphabet.clone(),
        label_height: LABEL_HEIGHT,
        label_padding: LABEL_PADDING,
        letter_width: LETTER_WIDTH,
    }
}

fn look(config: &Config) -> Look {
    let dark_labels = match config.theme {
        Theme::Dark => true,
        Theme::Light => false,
        // The opposite of the apps, so that labels stand out.
        Theme::Auto => !prefers_dark(),
    };
    Look {
        screens: screens(config.size),
        palette: high_contrast().unwrap_or(if dark_labels { DARK } else { LIGHT }),
        tongue: Tongue::choose(config.language, &language()),
    }
}

impl Resident {
    pub fn new(config: Config) -> Result<Self, Box<dyn std::error::Error>> {
        let mut desktop = Desktop::new(look(&config))?;
        desktop.set_shortcuts(&config.shortcuts);
        let screens = desktop.screens().to_vec();
        let front = Front::new(settings(&config), screens, desktop);
        Ok(Resident { config, front })
    }

    pub fn front(&self) -> &Front<Desktop> {
        &self.front
    }

    fn refresh_screens(&mut self) {
        let look = look(&self.config);
        self.front.configure(settings(&self.config), look.screens.clone());
        self.front.platform.set_look(look);
    }
}

impl Host for Resident {
    fn shortcut(&mut self, index: usize) {
        if let Some(&(_, what)) = ACTIVATIONS.get(index) {
            let screen = screen_under_foreground();
            self.front.handle(now(), Event::Activate { what, screen });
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
        if !self.front.platform.front_is_the_same() {
            self.front.handle(now(), Event::ScreenChanged);
        }
    }

    fn message_over(&mut self) {
        self.front.platform.end_message();
    }

    fn display_changed(&mut self) {
        self.front.handle(now(), Event::ScreenChanged);
        self.refresh_screens();
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    keyleap_win::run(Box::new(Resident::new(Config::default())?));
    Ok(())
}
