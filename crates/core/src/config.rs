//! What the person can change, and the text file it lives in.
//!
//! One `key = value` per line. A line we do not understand is skipped and the
//! default stays, so a typo never leaves the app without its shortcuts.

use crate::labels::{DEFAULT_ALPHABET, Labeler};
use crate::session::{Activation, Scope};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Auto,
    English,
    Spanish,
}

/// A system shortcut: modifiers plus a virtual key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: u32,
}

const NAMED: [(&str, u32); 19] = [
    ("Space", 0x20),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("CapsLock", 0x14),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Plus", 0xBB),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
    ("Pause", 0x13),
];

impl Shortcut {
    const fn alt(key: u32, shift: bool) -> Self {
        Shortcut {
            ctrl: false,
            alt: true,
            shift,
            win: false,
            key,
        }
    }

    /// Whether this is what is pressed, given the keys held. In the hook every
    /// modifier has a left and a right code.
    pub fn is_pressed(&self, key: u32, holds: impl Fn(u32) -> bool) -> bool {
        let either = |a: u32, b: u32| holds(a) || holds(b);
        self.key == key
            && self.shift == either(0xA0, 0xA1)
            && self.ctrl == either(0xA2, 0xA3)
            && self.alt == either(0xA4, 0xA5)
            && self.win == either(0x5B, 0x5C)
    }

    /// `Ctrl+Alt+J`. A lone key is refused: it would stop working everywhere
    /// else. Function keys are fine alone, except F12, which Windows keeps.
    pub fn parse(text: &str) -> Option<Self> {
        let mut shortcut = Shortcut::alt(0, false);
        shortcut.alt = false;
        for part in text.split('+').map(str::trim) {
            let part_of = |name: &str| part.eq_ignore_ascii_case(name);
            let flag = if part_of("Ctrl") {
                &mut shortcut.ctrl
            } else if part_of("Alt") {
                &mut shortcut.alt
            } else if part_of("Shift") {
                &mut shortcut.shift
            } else if part_of("Win") {
                &mut shortcut.win
            } else {
                if shortcut.key != 0 {
                    return None;
                }
                shortcut.key = key_code(part)?;
                continue;
            };
            *flag = true;
        }
        let alone = !(shortcut.ctrl || shortcut.alt || shortcut.win);
        let function_key = (0x70..=0x87).contains(&shortcut.key) && shortcut.key != 0x7B;
        (shortcut.key != 0 && (!alone || function_key)).then_some(shortcut)
    }
}

fn key_code(name: &str) -> Option<u32> {
    if let Some(&(_, code)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(code);
    }
    let upper = name.to_ascii_uppercase();
    match upper.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => Some(u32::from(*c)),
        [b'F', rest @ ..] if !rest.is_empty() => {
            let number: u32 = upper[1..].parse().ok()?;
            (1..=24).contains(&number).then(|| 0x6F + number)
        }
        // Keys whose sign depends on the layout.
        [b'#', ..] => u32::from_str_radix(&upper[1..], 16)
            .ok()
            .filter(|c| (1..255).contains(c)),
        _ => None,
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.win, "Win+"),
        ] {
            if on {
                f.write_str(name)?;
            }
        }
        match self.key {
            key @ (0x30..=0x39 | 0x41..=0x5A) => write!(f, "{}", key as u8 as char),
            key @ 0x70..=0x87 => write!(f, "F{}", key - 0x6F),
            key => match NAMED.iter().find(|&&(_, code)| code == key) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "#{key:02X}"),
            },
        }
    }
}

/// Every shortcut, in the order settings shows them.
pub const ACTIVATIONS: [(&str, Activation); 5] = [
    ("labels", Activation::Labels(Scope::ActiveWindow)),
    ("everywhere", Activation::Labels(Scope::Everything)),
    ("search", Activation::Search),
    ("grid", Activation::Grid),
    ("scroll", Activation::Scroll),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// In the order of `ACTIVATIONS`. `None` is a shortcut turned off.
    pub shortcuts: [Option<Shortcut>; ACTIVATIONS.len()],
    pub alphabet: String,
    /// Label size in percent.
    pub size: i32,
    pub theme: Theme,
    pub language: Language,
    /// File names of programs where the shortcuts stay off, in lower case.
    pub excluded: Vec<String>,
    /// The first run was finished or skipped.
    pub welcomed: bool,
}

pub const SIZES: std::ops::RangeInclusive<i32> = 80..=200;

impl Default for Config {
    fn default() -> Self {
        Config {
            shortcuts: [
                Some(Shortcut::alt(0xBE, false)),
                Some(Shortcut::alt(0xBE, true)),
                None,
                Some(Shortcut::alt(0xBC, false)),
                Some(Shortcut::alt(0xBD, false)),
            ],
            alphabet: DEFAULT_ALPHABET.to_owned(),
            size: 100,
            theme: Theme::Auto,
            language: Language::Auto,
            excluded: Vec::new(),
            welcomed: false,
        }
    }
}

const THEMES: [(&str, Theme); 3] = [
    ("auto", Theme::Auto),
    ("light", Theme::Light),
    ("dark", Theme::Dark),
];
const LANGUAGES: [(&str, Language); 3] = [
    ("auto", Language::Auto),
    ("en", Language::English),
    ("es", Language::Spanish),
];

fn is_shortcut(key: &str, name: &str) -> bool {
    key.strip_prefix("shortcut.") == Some(name)
}

fn pick<T: Copy>(options: &[(&str, T)], value: &str) -> Option<T> {
    options.iter().find(|(name, _)| *name == value).map(|&(_, v)| v)
}

fn name_of<'a, T: PartialEq>(options: &[(&'a str, T)], value: &T) -> &'a str {
    options
        .iter()
        .find(|(_, v)| v == value)
        .map_or("", |(name, _)| name)
}

impl Config {
    pub fn parse(text: &str) -> Self {
        let mut config = Config::default();
        let mut refused = Vec::new();
        let action = |key: &str| ACTIVATIONS.iter().position(|(name, _)| is_shortcut(key, name));
        let lines = text.trim_start_matches('\u{feff}').lines();
        let pairs = lines.filter_map(|line| line.split_once('='));
        let pairs: Vec<_> = pairs.map(|(key, value)| (key.trim(), value.trim())).collect();
        // The usual ones that change are free from the first line on, so that
        // the order does not matter.
        for index in pairs.iter().filter_map(|(key, _)| action(key)) {
            config.shortcuts[index] = None;
        }
        for (key, value) in pairs {
            if !config.set(key, value) {
                refused.extend(action(key));
            }
        }
        for index in refused {
            let usual = Config::default().shortcuts[index];
            if config.shortcuts[index].is_none() && !config.shortcuts.contains(&usual) {
                config.shortcuts[index] = usual;
            }
        }
        config
    }

    /// From the bytes of the file. Someone may have edited it with a program
    /// that saves in its own way. `None` when it is not text: what was in there
    /// is not ours to throw away.
    pub fn read(bytes: &[u8]) -> Option<Config> {
        let units = |pairs: &[u8], unit: fn([u8; 2]) -> u16| {
            let units = pairs.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
            String::from_utf16_lossy(&units.collect::<Vec<u16>>())
        };
        let text = match bytes {
            [0xFF, 0xFE, pairs @ ..] => units(pairs, u16::from_le_bytes),
            [0xFE, 0xFF, pairs @ ..] => units(pairs, u16::from_be_bytes),
            // One strange letter spoils its line, not the file.
            _ => String::from_utf8_lossy(bytes).into_owned(),
        };
        (!text.contains('\0')).then(|| Config::parse(&text))
    }

    /// Changes one setting. False, and nothing changes, when it makes no sense.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let done = match key {
            "letters" => Labeler::new(value).ok().map(|_| self.alphabet = value.to_owned()),
            "size" => value
                .parse()
                .ok()
                .filter(|size| SIZES.contains(size))
                .map(|size| self.size = size),
            "theme" => pick(&THEMES, value).map(|theme| self.theme = theme),
            "language" => pick(&LANGUAGES, value).map(|language| self.language = language),
            "welcomed" => value.parse().ok().map(|yes| self.welcomed = yes),
            // One line each: a comma may be part of a name.
            "excluded" if !value.is_empty() => {
                self.excluded.push(value.to_lowercase());
                Some(())
            }
            _ => ACTIVATIONS
                .iter()
                .position(|(name, _)| is_shortcut(key, name))
                .and_then(|i| self.set_shortcut(i, value)),
        };
        done.is_some()
    }

    fn set_shortcut(&mut self, index: usize, value: &str) -> Option<()> {
        if value == "off" {
            self.shortcuts[index] = None;
            return Some(());
        }
        let shortcut = Shortcut::parse(value)?;
        let taken = self.shortcuts.iter().position(|s| *s == Some(shortcut));
        if taken.is_some_and(|other| other != index) {
            return None;
        }
        self.shortcuts[index] = Some(shortcut);
        Some(())
    }
}

impl std::fmt::Display for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Off first: otherwise swapping two shortcuts could not be read back.
        for (name, _) in ACTIVATIONS {
            writeln!(f, "shortcut.{name} = off")?;
        }
        for ((name, _), shortcut) in ACTIVATIONS.iter().zip(&self.shortcuts) {
            if let Some(shortcut) = shortcut {
                writeln!(f, "shortcut.{name} = {shortcut}")?;
            }
        }
        writeln!(f, "letters = {}", self.alphabet)?;
        writeln!(f, "size = {}", self.size)?;
        writeln!(f, "theme = {}", name_of(&THEMES, &self.theme))?;
        writeln!(f, "language = {}", name_of(&LANGUAGES, &self.language))?;
        for name in &self.excluded {
            writeln!(f, "excluded = {name}")?;
        }
        writeln!(f, "welcomed = {}", self.welcomed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_program_with_a_comma_in_its_name_is_one_program() {
        let config = Config {
            excluded: vec!["notes, drafts.exe".into(), "game.exe".into()],
            ..Config::default()
        };
        assert_eq!(Config::parse(&config.to_string()), config);
    }

    #[test]
    fn a_broken_line_keeps_the_default() {
        let config = Config::parse("size = huge\nshortcut.labels = J\nletters = aa\nnonsense\ntheme = dark");
        assert_eq!(
            config,
            Config {
                theme: Theme::Dark,
                ..Config::default()
            }
        );
    }

    #[test]
    fn a_file_saved_by_another_program_is_still_read() {
        let config = Config {
            size: 125,
            ..Config::default()
        };
        let text = format!("\u{feff}{config}");
        let both = |unit: fn(u16) -> [u8; 2]| -> Vec<u8> { text.encode_utf16().flat_map(unit).collect() };
        for bytes in [
            text.clone().into_bytes(),
            both(u16::to_le_bytes),
            both(u16::to_be_bytes),
        ] {
            assert_eq!(Config::read(&bytes), Some(config.clone()));
        }
        assert_eq!(Config::read(b""), Some(Config::default()));
        // After a power cut some disks give back zeros.
        assert_eq!(Config::read(&[0; 200]), None);
    }

    /// The file as the app writes it, with one mistake.
    #[test]
    fn a_typo_in_a_shortcut_of_a_saved_file_keeps_the_default() {
        let text = Config::default().to_string().replace("Alt+Period", "Alt+Perid");
        assert_eq!(Config::parse(&text), Config::default());
        // Unless another action uses it already.
        let text = text.replace("Alt+Comma", "Alt+Period");
        let config = Config::parse(&text);
        assert_eq!(config.shortcuts[0], None);
        assert_eq!(config.shortcuts[3], Shortcut::parse("Alt+Period"));
    }

    /// Written by hand, with only what changes and in any order.
    #[test]
    fn the_order_of_the_lines_does_not_matter() {
        let config = Config::parse("shortcut.labels = Alt+Comma\nshortcut.grid = off");
        assert_eq!(config.shortcuts[0], Shortcut::parse("Alt+Comma"));
        assert_eq!(config.shortcuts[3], None);
        let config = Config::parse("shortcut.labels = Alt+Comma\nshortcut.grid = Alt+Period");
        assert_eq!(config.shortcuts[0], Shortcut::parse("Alt+Comma"));
        assert_eq!(config.shortcuts[3], Shortcut::parse("Alt+Period"));
        // The usual one of another action still belongs to it.
        let config = Config::parse("shortcut.labels = Alt+Comma");
        assert_eq!(config, Config::default());
    }

    #[test]
    fn two_actions_cannot_share_a_shortcut() {
        let mut config = Config::default();
        assert!(!config.set("shortcut.grid", "Alt+Period"));
        assert!(config.set("shortcut.grid", "Ctrl+Alt+G"));
    }

    #[test]
    fn a_lone_letter_or_f12_is_not_a_shortcut() {
        assert_eq!(Shortcut::parse("Shift+A"), None);
        assert_eq!(Shortcut::parse("F12"), None);
        assert!(Shortcut::parse("F8").is_some());
    }

    proptest! {
        #[test]
        fn what_is_saved_is_what_is_read(
            keys in prop::collection::vec((any::<bool>(), any::<bool>(), 1u32..255), 5),
            size in SIZES,
            excluded in prop::collection::vec("[a-z]{1,8}\\.exe", 0..4),
        ) {
            let mut config = Config { size, excluded, ..Config::default() };
            for (i, (ctrl, shift, key)) in keys.into_iter().enumerate() {
                let shortcut = Shortcut { ctrl, alt: true, shift, win: false, key };
                config.shortcuts[i] = (!config.shortcuts.contains(&Some(shortcut))).then_some(shortcut);
            }
            prop_assert_eq!(Config::parse(&config.to_string()), config);
        }
    }
}
