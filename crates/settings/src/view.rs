//! What the window is made of, before Windows knows about it.

use tagleap_core::config::{Language, Theme};
use tagleap_core::geometry::Rect;

/// Room around each control for the ring that shows the focus, at 100 %.
pub const RING: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Shortcuts,
    Labels,
    Programs,
    Windows,
}

pub const SECTIONS: [Section; 4] = [
    Section::Shortcuts,
    Section::Labels,
    Section::Programs,
    Section::Windows,
];

pub const SIZE_CHOICES: [i32; 5] = [80, 100, 125, 150, 200];
pub const THEMES: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];
pub const LANGUAGES: [Language; 3] = [Language::Auto, Language::English, Language::Spanish];
/// How many programs fit at once.
pub const PROGRAM_ROWS: usize = 9;
pub const PRACTICES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    Heading,
    Section(Section),
    Shortcut(usize),
    /// Turns a shortcut off and on.
    Switch(usize),
    Letter(char),
    /// By its place in the list, like the ones below.
    Size(usize),
    Theme(usize),
    Program(usize),
    MorePrograms,
    StartUp,
    Language(usize),
    Practice(usize),
    /// The way out of whatever stops the first run.
    Fix,
    Skip,
    Finish,
}

impl Id {
    /// The number Windows knows it by.
    pub fn code(self) -> u16 {
        let (family, index) = match self {
            Id::Heading => (0, 0),
            Id::Section(section) => (1, section as usize),
            Id::Shortcut(i) => (2, i),
            Id::Switch(i) => (3, i),
            Id::Letter(c) => (4, c as usize - 'a' as usize),
            Id::Size(i) => (5, i),
            Id::Theme(i) => (6, i),
            // There is no end to how many there are, only to how many show.
            Id::Program(i) => (7, i % PROGRAM_ROWS),
            Id::MorePrograms => (8, 0),
            Id::StartUp => (9, 0),
            Id::Language(i) => (10, i),
            Id::Practice(i) => (11, i),
            Id::Fix => (12, 0),
            Id::Skip => (13, 0),
            Id::Finish => (14, 0),
        };
        1000 + family * 100 + index as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button,
    Check,
    Radio,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub id: Id,
    pub role: Role,
    /// What it shows, at 100 % and without the ring.
    pub place: Rect,
    /// What a screen reader says.
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
    pub first: bool,
    pub stop: bool,
}

impl Control {
    fn new(id: Id, role: Role, place: Rect, name: impl Into<String>) -> Self {
        Control {
            id,
            role,
            place,
            name: name.into(),
            checked: false,
            enabled: true,
            first: true,
            stop: true,
        }
    }

    pub fn button(id: Id, place: Rect, name: impl Into<String>) -> Self {
        Control::new(id, Role::Button, place, name)
    }

    pub fn text(id: Id, place: Rect, name: impl Into<String>) -> Self {
        Control {
            stop: false,
            ..Control::new(id, Role::Text, place, name)
        }
    }

    pub fn check(id: Id, place: Rect, name: impl Into<String>, checked: bool) -> Self {
        Control {
            checked,
            ..Control::new(id, Role::Check, place, name)
        }
    }

    /// One of several that the arrows move among: Tab stops only once.
    pub fn in_group(self, index: usize) -> Self {
        Control {
            first: index == 0,
            stop: index == 0,
            ..self
        }
    }

    /// The members of a group of which one is chosen, if any is.
    pub fn radios(members: Vec<(Id, Rect, String)>, chosen: Option<usize>) -> impl Iterator<Item = Self> {
        members
            .into_iter()
            .enumerate()
            .map(move |(i, (id, place, name))| Control {
                checked: chosen == Some(i),
                first: i == 0,
                stop: i == chosen.unwrap_or(0),
                ..Control::new(id, Role::Radio, place, name)
            })
    }

    /// The pixels of the window it owns, ring included.
    pub fn pixels(&self, scale: i32) -> Rect {
        let p = self.place;
        let px = |value: i32| (value * scale + 50).div_euclid(100);
        Rect::new(
            px(p.left - RING),
            px(p.top - RING),
            px(p.right + RING),
            px(p.bottom + RING),
        )
    }
}

/// What the person is doing with a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Touch {
    pub focus: bool,
    pub hover: bool,
    pub pressed: bool,
    pub mnemonics: bool,
}
