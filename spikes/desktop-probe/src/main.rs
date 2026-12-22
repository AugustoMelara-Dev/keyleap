//! Wave 0: proves that a hosted Windows runner has a desktop we can work on.
//!
//! Opens Notepad, reads its elements with UI Automation, draws a label over one
//! of them, receives a simulated key without letting Notepad see it, clicks and
//! checks the result by asking Windows, not by trusting the click.

#[cfg(windows)]
mod probe;

#[cfg(windows)]
fn main() {
    if let Err(error) = probe::run() {
        println!("PROBE FAILED: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    println!("this probe only runs on Windows");
}
