//! Where the settings live, and how the settings window and the resident talk.
//!
//! The file is `%APPDATA%\\<name>\\settings.txt`: what the person chose and
//! nothing else.

use std::io::{self, Write};
use std::path::PathBuf;

use keyleap_core::config::Config;
use keyleap_core::name::APP_NAME;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::host::{LEND, RELOAD, SHOWING, STATUS};

pub fn settings_file() -> Option<PathBuf> {
    let folder = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(folder).join(APP_NAME).join("settings.txt"))
}

/// The defaults when there is no file or it cannot be read.
pub fn load() -> Config {
    let bytes = settings_file().and_then(|path| std::fs::read(path).ok());
    bytes.map_or_else(Config::default, |bytes| Config::parse(&text_of(&bytes)))
}

/// Someone may have edited it with a program that saves in its own way.
fn text_of(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, pairs @ ..] => {
            let units = pairs
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
            String::from_utf16_lossy(&units.collect::<Vec<u16>>())
        }
        // One strange letter spoils its line, not the file.
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Writes next to the file and then swaps them, so that a power cut never
/// leaves half a file. Tells the resident.
pub fn save(config: &Config) -> io::Result<()> {
    let path = settings_file().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    let draft = path.with_extension("new");
    let mut file = std::fs::File::create(&draft)?;
    file.write_all(config.to_string().as_bytes())?;
    // On the disk before it takes the place of the other.
    file.sync_all()?;
    drop(file);
    std::fs::rename(&draft, &path)?;
    reload_resident();
    Ok(())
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
    unsafe { FindWindowW(w!("KeyleapHost"), PCWSTR::null()) }.ok()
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
