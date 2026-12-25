//! What a program of ours looks like from outside: its icon, its details in
//! Explorer, its manifest and the pictures of the installer. Everything is drawn
//! by the core, so nothing here can drift away from the app.
//!
//! Build scripts call [`dress`]; the program of this crate writes what the
//! installer needs.

pub mod icon;
pub mod manifest;
pub mod picture;
pub mod png;
pub mod resource;

use std::path::PathBuf;

/// The same in the programs, the installer and the file names.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Puts the icon, the version and the manifest into the programs of the package
/// whose build script calls this. `file` like `tagleap.exe`; `description` is
/// what Task Manager shows.
///
/// The resource file is written here instead of calling a resource compiler:
/// both linkers read it, and building from Linux needs no extra tool.
pub fn dress(file: &str, description: &str) {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let folder = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR for build scripts");
    let path = PathBuf::from(folder).join("look.res");
    let resources = resource::program(file, description);
    std::fs::write(&path, resources).expect("OUT_DIR is writable");
    println!("cargo::rustc-link-arg-bins={}", path.display());
    // Ours is inside; without this the linker leaves another next to the program.
    println!("cargo::rustc-link-arg-bins=/MANIFEST:NO");
}
