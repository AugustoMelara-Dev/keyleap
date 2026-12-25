//! Programs: ours, the one in front, and the ones with a window.

use std::os::windows::process::CommandExt;
use std::path::Path;

use tagleap_core::name::APP_NAME;
use tagleap_core::raster::Icon;
use tagleap_core::session::Scope;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DestroyIcon, DrawIconEx, FindWindowExW, GetForegroundWindow, HICON,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::overlay::Surface;
use crate::windows_list::{class_of, process_of, visible};

/// A program with a window open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// File name in lower case, like `code.exe`: what the settings keep.
    pub file: String,
    /// What its author calls it, if the file says so.
    pub title: String,
    pub icon: Option<Icon>,
}

/// Apps from the store live inside a window of Windows itself.
fn guest_of(window: HWND) -> HWND {
    if class_of(window) != "ApplicationFrameWindow" {
        return window;
    }
    // SAFETY: a static name and a handle that may be gone, which only fails.
    unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), None) }.unwrap_or(window)
}

fn path_of(window: HWND) -> Option<String> {
    let window = guest_of(window);
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer and its length outlive the call; the handle is closed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_of(window)).ok()?;
        let read =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        read.ok()?;
    }
    Some(String::from_utf16_lossy(&path[..length as usize]))
}

fn file_of(path: &str) -> Option<String> {
    Some(path.rsplit('\\').next()?.to_lowercase())
}

/// The description in the version block of a file, in its first language.
fn title_of(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: the block has the size Windows asked for and outlives the
    // pointers into it, whose lengths come from the same calls.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        let query = |what: &str| {
            let (mut at, mut length) = (std::ptr::null_mut(), 0);
            VerQueryValueW(block.as_ptr().cast(), &HSTRING::from(what), &mut at, &mut length)
                .as_bool()
                .then_some((at, length as usize))
                .filter(|&(at, length)| !at.is_null() && length > 0)
        };
        let (language, bytes) = query(r"\VarFileInfo\Translation")?;
        if bytes < 4 {
            return None;
        }
        let [language, page] = language.cast::<[u16; 2]>().read_unaligned();
        let (text, length) = query(&format!(
            r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"
        ))?;
        let text = std::slice::from_raw_parts(text.cast::<u16>(), length);
        let text = String::from_utf16_lossy(text);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

/// The first icon of a file.
fn icon_of(path: &str) -> Option<Icon> {
    const SIDE: i32 = 48;
    let mut icon = HICON::default();
    let mut surface = Surface::new(SIDE, SIDE).ok()?;
    // SAFETY: the path and `icon` outlive the call, and what it creates is
    // destroyed here. Drawing ends before the pixels are read.
    let drawn = unsafe {
        let found = SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut icon), None, SIDE as u32);
        if found.is_err() || icon.is_invalid() {
            return None;
        }
        let drawn = DrawIconEx(surface.memory, 0, 0, icon, SIDE, SIDE, 0, None, DI_NORMAL);
        let _ = DestroyIcon(icon);
        drawn
    };
    drawn.ok()?;
    let mut pixels = surface.pixels().to_vec();
    // Old icons say nothing about how solid they are.
    if pixels.iter().all(|pixel| pixel >> 24 == 0) {
        for pixel in pixels.iter_mut().filter(|pixel| **pixel != 0) {
            *pixel |= 0xFF00_0000;
        }
    }
    Some(Icon { side: SIDE, pixels })
}

/// File name in lower case, like `code.exe`: what the settings keep.
pub fn program_in_front() -> Option<String> {
    // SAFETY: no arguments.
    file_of(&path_of(unsafe { GetForegroundWindow() })?)
}

/// The programs with a window on screen, front to back, without repeats.
pub fn programs_with_windows() -> Vec<Program> {
    let mut programs: Vec<Program> = Vec::new();
    for found in visible(Scope::Everything, &[]) {
        let path = path_of(found.window);
        let Some((path, file)) = path.and_then(|p| file_of(&p).map(|file| (p, file))) else {
            continue;
        };
        if programs.iter().all(|known| known.file != file) {
            let title = title_of(&path).unwrap_or_default();
            let icon = icon_of(&path);
            programs.push(Program { file, title, icon });
        }
    }
    programs
}

/// Starts one of our own programs, from the folder this one is in.
pub fn start_ours(name: &str, arguments: &[&str]) -> std::io::Result<()> {
    let path = std::env::current_exe()?.with_file_name(name);
    let flags = CREATE_NO_WINDOW.0;
    let command = std::process::Command::new(path)
        .args(arguments)
        .creation_flags(flags)
        .spawn();
    command.map(drop)
}

/// True for the first one. It lasts until the process ends.
pub fn is_the_only_one() -> bool {
    // SAFETY: a static name. The handle is left open on purpose.
    unsafe {
        match CreateMutexW(None, false, w!("Local\\TagLeapResident")) {
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => false,
        }
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

/// Where Windows notes what someone turned off in the Task Manager: the first
/// byte is odd then. Nothing documents it; `packaging/setup.iss` names it too.
const APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

fn is_turned_off_by_windows() -> bool {
    let (mut note, mut size) = ([0u8; 12], 12u32);
    // SAFETY: strings that outlive the call, and `note` has the size we say.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            &HSTRING::from(APP_NAME),
            RRF_RT_REG_BINARY,
            None,
            Some(note.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && note[0] % 2 == 1
}

fn command_for(resident: &Path) -> String {
    format!("\"{}\"", resident.display())
}

/// Whether Windows starts this copy of the app, and not another one.
pub fn starts_with_windows(resident: &Path) -> bool {
    let mut command = [0u16; 1024];
    let mut size = size_of_val(&command) as u32;
    // SAFETY: strings that outlive the call, and `command` has the size we say.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            &HSTRING::from(APP_NAME),
            RRF_RT_REG_SZ,
            None,
            Some(command.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let command = String::from_utf16_lossy(&command);
    let command = command.split('\0').next().unwrap_or_default().to_lowercase();
    found.is_ok() && command == command_for(resident).to_lowercase() && !is_turned_off_by_windows()
}

/// For this person only: no administrator needed.
pub fn set_starts_with_windows(on: bool, resident: &Path) -> bool {
    let name = HSTRING::from(APP_NAME);
    let command: Vec<u16> = (command_for(resident) + "\0").encode_utf16().collect();
    // SAFETY: strings that outlive the calls, and a length in bytes.
    unsafe {
        if on {
            // Fails when there is none, which is the usual thing.
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, &name);
            let length = (command.len() * 2) as u32;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                &name,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                length,
            )
            .is_ok()
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name).is_ok()
        }
    }
}
