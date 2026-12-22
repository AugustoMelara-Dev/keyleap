//! Wave 0: proves that a hosted Windows runner has a desktop we can work on.
//!
//! Opens Notepad, reads its elements with UI Automation, draws a label over one
//! of them, receives a simulated key without letting Notepad see it, clicks and
//! checks the result by asking Windows, not by trusting the click.

//!
//! Wave 1 adds measurements: `read`, `draw` and `act`.

#[cfg(windows)]
mod act;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod probe;
#[cfg(windows)]
mod read;

#[cfg(windows)]
fn main() {
    let mode = std::env::args().nth(2).unwrap_or_default();
    let result = match mode.as_str() {
        "read" => read::run(),
        "draw" => draw::run(),
        "act" => act::run(),
        _ => probe::run(),
    };
    if let Err(error) = result {
        println!("PROBE FAILED: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    println!("this probe only runs on Windows");
}
