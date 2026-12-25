//! A window made of real Windows controls that the app paints. Windows gives
//! the focus, the Tab order, the mnemonics and what a screen reader needs; the
//! app says which controls there are and draws every pixel.

mod controls;
mod frame;
mod keys;
mod surface;

pub use frame::{bring_to_front, run};
pub use keys::{key_sign, letter_rows, types_with_alt_gr};

use tagleap_core::geometry::Rect;
use tagleap_core::raster::{Canvas, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button,
    Check,
    Radio,
    /// Not for the keyboard: something a screen reader can read.
    Text,
}

/// One control, as it should be now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    /// Above 100: Windows keeps the first ones.
    pub id: u16,
    pub role: Role,
    /// In pixels of the window.
    pub place: Rect,
    /// What a screen reader says. `&` goes before the mnemonic.
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
    /// Starts a group: the arrows move inside it.
    pub first: bool,
    /// Tab stops here.
    pub stop: bool,
}

/// What the person is doing with a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Touch {
    pub focus: bool,
    pub hover: bool,
    pub pressed: bool,
    /// Underline the mnemonics.
    pub mnemonics: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pressed {
    pub key: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

/// What the app asks for after an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Close,
    Focus(u16),
    /// For screen readers.
    Say(String),
}

/// The colours of the title bar.
pub struct TitleBar {
    pub dark: bool,
    /// `None` leaves it to Windows, as contrast themes want.
    pub color: Option<Color>,
    /// Only the button that closes: no icon and nothing else to press.
    pub bare: bool,
}

/// What the app behind the window does. Everything arrives on one thread.
pub trait Window {
    fn title(&self) -> String;
    /// Inside the frame, at 100 %.
    fn size(&self) -> (i32, i32);
    fn title_bar(&self) -> TitleBar;
    fn controls(&self, scale: i32) -> Vec<Control>;
    /// What lies behind the controls.
    fn draw(&self, canvas: &mut Canvas<'_>, scale: i32);
    fn draw_control(&self, canvas: &mut Canvas<'_>, id: u16, touch: Touch, scale: i32);
    /// `by_hand` when a mouse or a key of this computer did it, and not a program.
    fn clicked(&mut self, id: u16, by_hand: bool);
    /// While true every key goes to `key` and does nothing else.
    fn wants_keys(&self) -> bool;
    fn key(&mut self, pressed: Pressed);
    fn escape(&mut self);
    fn activated(&mut self, active: bool);
    /// Colours or language are different.
    fn look_changed(&mut self);
    /// Milliseconds until `tick`, if the app waits for something.
    fn wait(&self) -> Option<u32>;
    fn tick(&mut self);
    fn wishes(&mut self) -> Vec<Wish>;
}
