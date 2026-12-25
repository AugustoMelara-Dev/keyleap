//! Where the settings live, and how the settings window and the resident talk.
//!
//! The file is `%APPDATA%\\<name>\\settings.txt`: what the person chose and
//! nothing else.

use std::io::{self, Write};
use std::path::PathBuf;

use tagleap_core::config::Config;
use tagleap_core::name::APP_NAME;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::host::{LEND, RELOAD, SHOWING, STATUS};

pub fn settings_file() -> Option<PathBuf> {
    let folder = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(folder).join(APP_NAME).join("settings.txt"))
}

/// `Ok(None)` when there is no file. An error when there is one that nobody can
/// read: that is not a first run.
pub fn load() -> io::Result<Option<Config>> {
    let path = settings_file().ok_or(io::ErrorKind::NotFound)?;
    match std::fs::read(path) {
        Ok(bytes) => Config::read(&bytes).map_or(Err(io::ErrorKind::InvalidData.into()), |c| Ok(Some(c))),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

/// Writes next to the file and then swaps them, so that a power cut never
/// leaves half a file. Tells the resident. `known` is what the file said the last
/// time we looked: with anything else in it, it is kept beside the new one.
pub fn save(config: &Config, known: Option<&Config>) -> io::Result<()> {
    let done = write(config, known);
    // Also after a failure: it gives back the shortcuts that we borrowed.
    reload_resident();
    done
}

fn write(config: &Config, known: Option<&Config>) -> io::Result<()> {
    let path = settings_file().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    let draft = path.with_extension("new");
    let mut file = std::fs::File::create(&draft)?;
    file.write_all(config.to_string().as_bytes())?;
    // On the disk before it takes the place of the other.
    file.sync_all()?;
    drop(file);
    let ours = match load() {
        Ok(there) => there.is_none() || there.as_ref() == known,
        Err(_) => false,
    };
    if !ours {
        std::fs::rename(&path, path.with_extension("old"))?;
    }
    std::fs::rename(&draft, &path)
}

/// Asks the resident to let go of its shortcuts, so that this window can hear
/// them. They come back on `reload_resident` or when another window comes to
/// the front, whatever happens to us.
pub fn borrow_shortcuts() {
    tell(LEND);
}

pub fn reload_resident() {
    tell(RELOAD);
}

fn tell(message: u32) {
    if let Some(resident) = resident() {
        // SAFETY: plain values; it fails if the resident just closed.
        let _ = unsafe { PostMessageW(Some(resident), message, WPARAM(0), LPARAM(0)) };
    }
}

pub(crate) fn resident() -> Option<HWND> {
    // SAFETY: static strings.
    unsafe { FindWindowW(w!("TagLeapHost"), PCWSTR::null()) }.ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resident {
    NotRunning,
    Paused,
    /// `taken` has a bit for each shortcut that another program keeps.
    Running {
        taken: u32,
        /// There are labels on screen.
        showing: bool,
    },
}

/// How the resident is doing. Waits a quarter of a second at most.
pub fn resident_status() -> Resident {
    let Some(window) = resident() else {
        return Resident::NotRunning;
    };
    let mut answer = 0usize;
    // SAFETY: `answer` outlives the call.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            STATUS,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            250,
            Some(&mut answer),
        )
    };
    match answer as u32 {
        _ if sent.0 == 0 => Resident::NotRunning,
        1 => Resident::Paused,
        bits => Resident::Running {
            taken: (bits & !SHOWING) >> 1,
            showing: bits & SHOWING != 0,
        },
    }
}
