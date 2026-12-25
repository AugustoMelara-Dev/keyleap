//! Everything the window knows and what each action does to it.

use std::collections::{BTreeMap, BTreeSet};

use tagleap_core::config::{ACTIVATIONS, Config, Shortcut, Theme};
use tagleap_core::paint::{self, Palette};
use tagleap_core::raster::{Font, Icon};
use tagleap_core::words::Tongue;

use crate::colors::{self, Colors};
use crate::copy::{self, say};
use crate::keycaps::{self, Signs};
use crate::view::{Id, LANGUAGES, PRACTICES, PROGRAM_ROWS, SIZE_CHOICES, Section, THEMES};

/// Easiest letters first, so that one that comes back takes its old place.
const EASE: &str = "sadfjklewcmpghiruoqtvnxyzb";
/// Tried in this order when another program keeps the shortcut.
const ALTERNATIVES: [&str; 5] = ["Alt+Period", "Alt+J", "F8", "Ctrl+Shift+Space", "Alt+Shift+J"];
/// Our own windows: turning the shortcuts off here would be a trap.
const OURS: [&str; 2] = ["tagleap.exe", "tagleap-settings.exe"];
/// Ticks of the first run before saying that the app did not start.
const PATIENCE: u32 = 6;

/// Why a shortcut cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    NeedsModifier,
    Reserved,
    /// By another action, by its place in the list.
    UsedHere(usize),
    Taken,
}

/// How the resident is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resident {
    NotRunning,
    Paused,
    Running { taken: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Save,
    /// The resident lets go of its shortcuts while a new one is pressed.
    LendShortcuts,
    LookForPrograms,
    StartWithWindows(bool),
    StartResident,
    Focus(Id),
    Say(String),
    Close,
}

#[derive(Debug, Clone, Default)]
pub struct Welcome {
    pub done: [bool; PRACTICES],
    /// The last click was not made with the labels.
    pub by_hand: bool,
    pub waited: u32,
}

impl Welcome {
    pub fn count(&self) -> usize {
        self.done.iter().filter(|done| **done).count()
    }
}

/// What the first run has to solve before going on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Starting,
    NotRunning,
    Paused,
    Taken,
}

/// What Windows says, not what the person chose here.
#[derive(Debug, Clone)]
pub struct System {
    /// Like `es-HN`.
    pub language: String,
    pub dark: bool,
    pub contrast: Option<Palette>,
    pub starts_with_windows: bool,
    /// The letters of each row of the keyboard.
    pub keyboard: [String; 3],
    pub signs: Signs,
    /// Whether AltGr, with or without Shift, types something with that key.
    pub types_with_alt_gr: fn(u32, bool) -> bool,
}

pub struct State {
    pub config: Config,
    /// What the file says, as far as we know.
    pub saved: Option<Config>,
    /// What each shortcut was before someone turned it off here.
    turned_off: [Option<Shortcut>; ACTIVATIONS.len()],
    pub system: System,
    pub section: Section,
    pub resident: Resident,
    /// There are labels on screen, over this window too.
    pub showing: bool,
    /// The shortcut that waits for its new keys.
    pub recording: Option<usize>,
    pub note: Option<(usize, Note)>,
    /// The person tried to leave fewer than three letters.
    pub too_few: bool,
    /// The last change could not be written.
    pub unsaved: bool,
    /// Stays the same while the person checks and unchecks.
    pub programs: Vec<String>,
    /// What each file calls itself, for the ones that are open.
    titles: BTreeMap<String, String>,
    /// The icon of each file, for the ones that are open and have one.
    pub icons: BTreeMap<String, Icon>,
    pub program_page: usize,
    pub welcome: Option<Welcome>,
}

impl State {
    pub fn new(config: Config, system: System, first_run: bool) -> Self {
        let mut state = State {
            saved: Some(config.clone()),
            turned_off: [None; ACTIVATIONS.len()],
            config,
            system,
            section: Section::Shortcuts,
            resident: Resident::NotRunning,
            showing: false,
            recording: None,
            note: None,
            too_few: false,
            unsaved: false,
            programs: Vec::new(),
            titles: BTreeMap::new(),
            icons: BTreeMap::new(),
            program_page: 0,
            welcome: first_run.then(Welcome::default),
        };
        if first_run {
            // From now on it counts as seen, whatever happens to this window.
            state.config.welcomed = true;
            if state.config.shortcuts[0].is_none() {
                state.config.shortcuts[0] = state.alternative();
            }
        }
        state
    }

    /// The settings file, each time this window comes to the front. `None` when
    /// it is not there or cannot be read.
    pub fn file_says(&mut self, now: Option<Config>) {
        if now.is_some() && now != self.saved {
            self.config = now.clone().unwrap_or_default();
            self.saved = now;
        }
    }

    pub fn tongue(&self) -> Tongue {
        Tongue::choose(self.config.language, &self.system.language)
    }

    pub fn colors(&self) -> Colors {
        match (&self.system.contrast, self.system.dark) {
            (Some(palette), _) => colors::contrast(palette),
            (None, true) => colors::DARK,
            (None, false) => colors::LIGHT,
        }
    }

    /// How labels look with a theme, exactly as the resident decides it.
    pub fn labels(&self, theme: Theme) -> Palette {
        let dark = match theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => !self.system.dark,
        };
        let ours = if dark { paint::DARK } else { paint::LIGHT };
        self.system.contrast.unwrap_or(ours)
    }

    /// The one that `Theme::Auto` did not choose.
    pub fn other_theme(&self) -> Theme {
        if self.system.dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    /// What is wrong with a shortcut, if anything is.
    pub fn note_of(&self, index: usize) -> Option<Note> {
        let said = self.note.filter(|&(at, _)| at == index).map(|(_, note)| note);
        said.or_else(|| self.is_taken(index).then_some(Note::Taken))
    }

    fn is_taken(&self, index: usize) -> bool {
        let taken = matches!(self.resident, Resident::Running { taken } if taken >> index & 1 == 1);
        taken && self.recording.is_none() && self.config.shortcuts[index].is_some()
    }

    pub fn program_pages(&self) -> usize {
        self.programs.len().div_ceil(PROGRAM_ROWS).max(1)
    }

    pub fn programs_shown(&self) -> impl Iterator<Item = (usize, &String)> {
        let start = self.program_page * PROGRAM_ROWS;
        self.programs.iter().enumerate().skip(start).take(PROGRAM_ROWS)
    }

    /// How to call a program: by its name, or by its file when it has none that
    /// we can write, or another one is called the same.
    pub fn title_of(&self, file: &str) -> String {
        if file.eq_ignore_ascii_case("explorer.exe") {
            return say(self.tongue(), copy::EXPLORER).to_owned();
        }
        let title = self.titles.get(file).filter(|title| {
            let same = self.titles.values().filter(|other| other == title).count();
            same == 1 && !title.is_empty() && Font::Text.can_write(title)
        });
        if let Some(title) = title {
            return title.clone();
        }
        // Not open now: its file says enough, if nobody else is called that.
        let name = file.trim_end_matches(".exe");
        let mut letters = name.chars();
        let name: String = letters
            .next()
            .map(|c| c.to_ascii_uppercase())
            .into_iter()
            .chain(letters)
            .collect();
        let known = self.titles.contains_key(file) || self.titles.values().any(|title| *title == name);
        if known || name.is_empty() {
            file.to_owned()
        } else {
            name
        }
    }

    pub fn trouble(&self) -> Option<Trouble> {
        let welcome = self.welcome.as_ref()?;
        match self.resident {
            _ if welcome.count() == PRACTICES => None,
            Resident::NotRunning if welcome.waited < PATIENCE => Some(Trouble::Starting),
            Resident::NotRunning => Some(Trouble::NotRunning),
            Resident::Paused => Some(Trouble::Paused),
            Resident::Running { .. } => self.is_taken(0).then_some(Trouble::Taken),
        }
    }

    /// The next shortcut worth trying for the labels.
    pub fn alternative(&self) -> Option<Shortcut> {
        let options: Vec<Shortcut> = ALTERNATIVES
            .iter()
            .filter_map(|text| Shortcut::parse(text))
            .collect();
        let now = options.iter().position(|o| Some(*o) == self.config.shortcuts[0]);
        let from = now.map_or(0, |at| at + 1);
        let turn = options.iter().cycle().skip(from).take(options.len());
        turn.copied().find(|o| !self.config.shortcuts.contains(&Some(*o)))
    }

    pub fn clicked(&mut self, id: Id, by_hand: bool) -> Vec<Effect> {
        // A second click on the same shortcut only leaves it as it was.
        let only_stops = matches!(id, Id::Shortcut(index) if self.recording == Some(index));
        let mut effects = self.stop_recording();
        self.note = None;
        self.too_few = false;
        match id {
            Id::Heading => {}
            Id::Section(section) => {
                self.section = section;
                if section == Section::Programs {
                    self.programs.clear();
                    effects.push(Effect::LookForPrograms);
                }
            }
            Id::Shortcut(_) if only_stops => {}
            Id::Shortcut(index) => effects.extend(self.record(index)),
            Id::Switch(index) => {
                let before = [self.turned_off[index], Config::default().shortcuts[index]];
                let is_free = |s: &Shortcut| !self.config.shortcuts.contains(&Some(*s));
                let free = before.into_iter().flatten().find(is_free);
                match (self.config.shortcuts[index], free) {
                    (None, None) => {
                        effects.extend(self.record(index));
                        effects.push(Effect::Focus(Id::Shortcut(index)));
                    }
                    (now, free) => {
                        self.turned_off[index] = now;
                        self.config.shortcuts[index] = if now.is_some() { None } else { free };
                        effects.push(Effect::Save);
                    }
                }
            }
            Id::Letter(letter) => effects.push(self.toggle_letter(letter)),
            Id::Size(i) => {
                self.config.size = SIZE_CHOICES[i];
                effects.push(Effect::Save);
            }
            Id::Theme(i) => {
                self.config.theme = THEMES[i];
                effects.push(Effect::Save);
            }
            Id::Language(i) => {
                self.config.language = LANGUAGES[i];
                effects.push(Effect::Save);
            }
            Id::Program(i) => {
                let excluded = &mut self.config.excluded;
                if let Some(name) = self.programs.get(i) {
                    match excluded.iter().position(|e| e == name) {
                        Some(at) => drop(excluded.remove(at)),
                        None => excluded.push(name.clone()),
                    }
                    effects.push(Effect::Save);
                }
            }
            Id::MorePrograms => self.program_page = (self.program_page + 1) % self.program_pages(),
            Id::StartUp => {
                let on = !self.system.starts_with_windows;
                self.system.starts_with_windows = on;
                effects.push(Effect::StartWithWindows(on));
            }
            Id::Practice(i) => effects.extend(self.practise(i, by_hand)),
            Id::Fix => effects.extend(self.fix()),
            Id::Skip | Id::Finish => effects.push(Effect::Close),
        }
        effects
    }

    fn record(&mut self, index: usize) -> Vec<Effect> {
        self.recording = Some(index);
        self.note = None;
        let said = say(self.tongue(), copy::RECORDING);
        vec![Effect::LendShortcuts, Effect::Say(said.to_owned())]
    }

    /// Saving gives the resident its shortcuts back.
    pub fn stop_recording(&mut self) -> Vec<Effect> {
        self.recording.take().map(|_| Effect::Save).into_iter().collect()
    }

    /// What was pressed while a shortcut waits. Modifiers alone keep it waiting.
    pub fn key(&mut self, pressed: Shortcut) -> Vec<Effect> {
        const TAB: u32 = 0x09;
        const ESCAPE: u32 = 0x1B;
        const MODIFIERS: [u32; 5] = [0x10, 0x11, 0x12, 0x5B, 0x5C];
        let Some(index) = self.recording else {
            return Vec::new();
        };
        let bare = !(pressed.ctrl || pressed.alt || pressed.win);
        if MODIFIERS.contains(&pressed.key) {
            return Vec::new();
        }
        if bare && matches!(pressed.key, TAB | ESCAPE) {
            return self.stop_recording();
        }
        let used = self.config.shortcuts.iter().position(|s| *s == Some(pressed));
        let note = match used.filter(|&other| other != index) {
            _ if is_reserved(pressed) || self.types_a_sign(pressed) => Some(Note::Reserved),
            Some(other) => Some(Note::UsedHere(other)),
            None if Shortcut::parse(&pressed.to_string()) != Some(pressed) => Some(Note::NeedsModifier),
            None => None,
        };
        if let Some(note) = note {
            // It keeps listening: the next try is one key away.
            self.note = Some((index, note));
            return vec![Effect::Say(copy::note(self.tongue(), note))];
        }
        self.config.shortcuts[index] = Some(pressed);
        self.note = None;
        let keys = keycaps::sentence(pressed, self.tongue(), self.system.signs);
        let mut effects = self.stop_recording();
        effects.push(Effect::Say(keys));
        effects
    }

    /// AltGr arrives as Ctrl plus Alt.
    fn types_a_sign(&self, s: Shortcut) -> bool {
        s.ctrl && s.alt && !s.win && (self.system.types_with_alt_gr)(s.key, s.shift)
    }

    fn toggle_letter(&mut self, letter: char) -> Effect {
        let alphabet = &self.config.alphabet;
        let rank = |c: char| EASE.find(c);
        let next = if alphabet.contains(letter) {
            alphabet.replace(letter, "")
        } else {
            let at = alphabet
                .find(|c| rank(c) > rank(letter))
                .unwrap_or(alphabet.len());
            format!("{}{letter}{}", &alphabet[..at], &alphabet[at..])
        };
        if self.config.set("letters", &next) {
            Effect::Save
        } else {
            self.too_few = true;
            Effect::Say(say(self.tongue(), copy::THREE_AT_LEAST).to_owned())
        }
    }

    fn practise(&mut self, index: usize, by_hand: bool) -> Vec<Effect> {
        let tongue = self.tongue();
        let Some(welcome) = &mut self.welcome else {
            return Vec::new();
        };
        welcome.by_hand = by_hand;
        if by_hand {
            return vec![Effect::Say(say(tongue, copy::BY_HAND).to_owned())];
        }
        welcome.done[index] = true;
        let (first, second) = copy::STEPS[welcome.count()];
        let said = format!("{} {}", say(tongue, first), say(tongue, second));
        let mut effects = vec![Effect::Say(said)];
        if welcome.count() == PRACTICES {
            effects.push(Effect::Focus(Id::Finish));
        }
        effects
    }

    fn fix(&mut self) -> Vec<Effect> {
        match self.trouble() {
            Some(Trouble::NotRunning) => {
                self.welcome.iter_mut().for_each(|w| w.waited = 0);
                vec![Effect::StartResident]
            }
            Some(Trouble::Taken) => {
                self.config.shortcuts[0] = self.alternative().or(self.config.shortcuts[0]);
                vec![Effect::Save]
            }
            _ => Vec::new(),
        }
    }

    /// The programs with a window. The ones left out go first, open or not.
    /// The ones already in the list keep their place: the click that brings
    /// this window to the front is still on its way to one of them.
    pub fn set_programs(&mut self, open: Vec<(String, String)>) {
        self.titles.extend(open.iter().cloned());
        let left_out: BTreeSet<String> = self.config.excluded.iter().cloned().collect();
        let open = open.into_iter().map(|(file, _)| file);
        for file in left_out.into_iter().chain(open) {
            if !self.programs.contains(&file) && !OURS.contains(&file.as_str()) {
                self.programs.push(file);
            }
        }
        self.program_page = self.program_page.min(self.program_pages() - 1);
    }

    /// How the resident answered this time.
    pub fn set_resident(&mut self, resident: Resident) {
        self.resident = resident;
        if let Some(welcome) = &mut self.welcome {
            match resident {
                Resident::NotRunning => welcome.waited += 1,
                _ => welcome.waited = 0,
            }
        }
    }
}

/// Taking these from every program would do harm.
fn is_reserved(s: Shortcut) -> bool {
    const F4: u32 = 0x73;
    const F12: u32 = 0x7B;
    let only_ctrl = s.ctrl && !s.alt && !s.win && !s.shift;
    let everyday = "ACFNOPSTVWXYZ".bytes().any(|c| u32::from(c) == s.key);
    let system = matches!(s.key, 0x09 | 0x0D | 0x1B | 0x20) && s.alt && !s.ctrl && !s.win;
    let lock = s.win && !s.ctrl && !s.alt && s.key == u32::from(b'L');
    only_ctrl && everyday || s.alt && s.key == F4 || s.key == F12 || system || lock
}

const _: () = assert!(ACTIVATIONS.len() == copy::ACTIONS.len());
