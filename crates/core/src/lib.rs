//! Pure logic: no Windows, no clock of its own, no I/O.

pub mod capture;
pub mod config;
mod folds;
pub mod front;
pub mod geometry;
#[rustfmt::skip]
mod glyphs;
pub mod grid;
pub mod hit;
pub mod keys;
pub mod labels;
pub mod layout;
pub mod lens;
pub mod name;
pub mod paint;
pub mod patience;
pub mod raster;
pub mod scene;
pub mod search;
pub mod session;
pub mod target;
pub mod words;

/// How many random sequences each property gets. `PROPERTY_CASES=100000` is
/// the bar for a release; the default keeps every commit fast.
#[cfg(test)]
fn test_cases() -> u32 {
    std::env::var("PROPERTY_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(400)
}
