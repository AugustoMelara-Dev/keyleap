//! The words the session and the outside world share.

use crate::geometry::{Point, Rect};
use crate::keys::{Key, Modifiers};
use crate::target::{Target, TargetId};

/// Longest wait for an app to answer before showing what there is, or nothing.
pub const READ_LIMIT_MS: u64 = 3000;
/// Longest time a click may take. Later than this, the person has moved on.
pub const CLICK_LIMIT_MS: u64 = 700;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    ActiveWindow,
    Everything,
    /// Only what the last click opened.
    Opened,
}

/// The shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    Labels(Scope),
    Search,
    Grid,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    Double,
    Middle,
    MoveOnly,
}

impl Click {
    /// Held while typing the last letter.
    pub fn from_modifiers(m: Modifiers) -> Self {
        // AltGr, the right Alt of many keyboards, arrives as Ctrl plus Alt.
        match (m.shift, m.ctrl && !m.alt, m.alt) {
            (true, true, _) => Click::MoveOnly,
            (true, false, _) => Click::Right,
            (false, true, _) => Click::Middle,
            (false, false, true) => Click::Double,
            (false, false, false) => Click::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Click,
    Scroll,
}

/// Which reading or click an answer belongs to. Old answers are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Turn(pub u32);

/// Why a click did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Moved,
    Gone,
    Covered,
    /// The window belongs to a program running as administrator.
    Elevated,
    TimedOut,
}

/// What Windows says when asked for the rights of another program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rights {
    Administrator,
    Usual,
    /// It would not tell. An administrator of another account does that.
    Secret,
    /// The program is not there any more.
    Nobody,
}

impl Rights {
    /// Whether it would ignore our clicks, and keep the keys to itself.
    pub fn are_above(self, ours: Rights) -> bool {
        ours != Rights::Administrator && matches!(self, Rights::Administrator | Rights::Secret)
    }
}

/// Short messages for the person. The app words them in their language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    NothingFound,
    AppNotAnswering,
    Refused(Refusal),
    KeyboardUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Activate {
        what: Activation,
        screen: Rect,
    },
    Found {
        turn: Turn,
        targets: Vec<Target>,
        last: bool,
    },
    ReadFailed {
        turn: Turn,
        why: Refusal,
    },
    Key(Key),
    /// The window in front changed or closed, or the displays did.
    ScreenChanged,
    /// The window in front moved, and its labels are not on it any more.
    WindowMoved,
    Clicked {
        turn: Turn,
    },
    /// The click of this turn opened a menu: its letters come without asking.
    /// Pressing the shortcut for them would close it in many programs.
    MenuOpened {
        turn: Turn,
    },
    ClickRefused {
        turn: Turn,
        why: Refusal,
    },
    /// The keyboard hook could not be installed or was lost.
    CaptureLost(Notice),
    Tick,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    Line,
    HalfPage,
    ToEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Read {
        turn: Turn,
        scope: Scope,
        purpose: Purpose,
    },
    /// Forget everything read, and the reading or click in progress.
    Abandon,
    /// `Esc` as a system shortcut, from the first moment to the last: the only
    /// way out before there is anything on screen, and the safety net after.
    WatchEscape(bool),
    Capture(bool),
    /// Look at what `Session::view` returns now.
    Draw,
    Clear,
    Click {
        turn: Turn,
        target: TargetId,
        how: Click,
    },
    /// From the grid: a place, not an element.
    ClickAt {
        turn: Turn,
        point: Point,
        how: Click,
    },
    Scroll {
        target: TargetId,
        direction: Direction,
        amount: Amount,
    },
    Tell(Notice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub target: Target,
    pub label: String,
    pub place: Rect,
}

impl Query {
    /// Nothing to look for yet: everything matches and nothing is marked.
    pub fn is_blank(&self) -> bool {
        crate::search::fold(&self.text).trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// Indices into the entries, best first.
    pub matches: Vec<usize>,
    pub selected: usize,
}

/// What is on screen, for whoever draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View<'a> {
    Nothing,
    Labels {
        entries: &'a [Entry],
        typed: &'a str,
        keep_going: bool,
    },
    Search {
        entries: &'a [Entry],
        query: &'a Query,
    },
    Grid(GridView<'a>),
    Scroll {
        area: Rect,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridView<'a> {
    pub area: Rect,
    /// The first part chosen: later ones are inside it.
    pub block: Rect,
    /// The letters that led here.
    pub path: &'a str,
    pub cells: &'a [crate::grid::Cell],
    pub typed: &'a str,
}

/// How labels look, as far as deciding goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub alphabet: String,
    /// In pixels at 100 %. Each screen multiplies them by its own scale.
    pub label_height: i32,
    pub label_padding: i32,
    pub letter_width: i32,
}

impl Settings {
    pub fn label_size(&self, letters: usize, scale: i32) -> (i32, i32) {
        let scaled = |pixels: i32| (pixels * scale + 50) / 100;
        (
            scaled(self.label_padding) * 2 + scaled(self.letter_width) * letters as i32,
            scaled(self.label_height),
        )
    }
}
