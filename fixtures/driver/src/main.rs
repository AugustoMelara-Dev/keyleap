//! Uses the app the way a person would: physical keys in, clicks out, and the
//! apps below say what they received. Runs the same resident that ships.
//!
//! - `driver <folder> [clicks]`: what must always hold, on a window of ours.
//! - `driver film <folder> [scene]`: a video of each function.
//! - `driver matrix <folder> <app>`: how well it works in one app, in numbers.

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod changes;
#[cfg(windows)]
mod checks;
#[cfg(any(windows, test))]
mod expected;
#[cfg(windows)]
mod film;
#[cfg(windows)]
mod hands;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod matrix;
#[cfg(windows)]
mod modes;
#[cfg(windows)]
mod outside;
#[cfg(windows)]
mod probe;
#[cfg(windows)]
mod scale;
#[cfg(windows)]
mod spy;
#[cfg(windows)]
mod tries;

fn main() {
    #[cfg(windows)]
    spy::start(match std::env::args().nth(1).as_deref() {
        Some("matrix") => matrix::run,
        Some("film") => film::run,
        _ => checks::run,
    });
}
