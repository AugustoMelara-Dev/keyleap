#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    let first_run = std::env::args().any(|argument| argument == "--welcome");
    if tagleap_settings::app::run(first_run).is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This app runs on Windows.");
}
