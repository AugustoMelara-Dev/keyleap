//! Everything that talks to Windows, and the only crate with `unsafe`.
#![cfg(windows)]

mod desktop;
mod host;
mod keyboard;
mod mouse;
mod overlay;
mod reader;
mod system;
mod tree;
mod verify;
mod windows_list;

pub use desktop::Desktop;
pub use host::{Host, now, run};
pub use overlay::Look;
pub use system::{high_contrast, language, prefers_dark};
pub use windows_list::{screen_under_foreground, screens};
