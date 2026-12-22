#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    if keyleap::resident::run().is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This app runs on Windows.");
}
