//! A window with known buttons. Its title always says what was clicked last
//! and how many clicks there were: "<count> <kind> <button>".

#[cfg(windows)]
mod app;

fn main() {
    #[cfg(windows)]
    app::run().expect("the fixture could not start");
}
