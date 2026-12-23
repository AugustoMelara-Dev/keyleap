//! The settings window and the first run. Everything but `app` is a pure
//! function of the state, so any system can test what each state looks like.

#[cfg(windows)]
pub mod app;
pub mod colors;
mod copy;
mod keycaps;
pub mod pages;
pub mod pen;
pub mod state;
pub mod view;
