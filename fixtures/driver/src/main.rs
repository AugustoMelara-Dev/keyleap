//! Uses the app the way a person would: physical keys in, clicks out, and the
//! apps below say what they received. Runs the same resident that ships.

#[cfg(windows)]
mod checks;
#[cfg(windows)]
mod hands;
#[cfg(windows)]
mod spy;

fn main() {
    #[cfg(windows)]
    spy::start(checks::run);
}
