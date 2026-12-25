//! Everything that talks to Windows, and the only crate with `unsafe`.
#![cfg(windows)]

mod desktop;
mod hand;
mod host;
mod keyboard;
mod kinds;
mod mouse;
mod overlay;
mod programs;
mod reader;
mod same;
mod store;
mod system;
mod tray;
mod tree;
pub mod ui;
mod verify;
mod windows_list;

pub use desktop::Desktop;
pub use host::{Host, SHOWING, now, quit, run};
pub use overlay::Look;
pub use programs::*;
pub use store::{Resident as ResidentStatus, borrow_shortcuts, load, resident_status, save, settings_file};
pub use system::{high_contrast, language, prefers_dark, taskbar_is_dark};
pub use windows_list::{is_lesson_in_front, screen_under_foreground, screens};
