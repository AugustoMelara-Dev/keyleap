//! Programs: ours, the one in front, and the ones with a window.

use std::os::windows::process::CommandExt;
use std::path::Path;

use keyleap_core::name::APP_NAME;
use keyleap_core::session::Scope;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::windows_list::{process_of, visible};

fn program_of(window: HWND) -> Option<String> {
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
    let path = String::from_utf16_lossy(&path[..length as usize]);
    Some(path.rsplit('\\').next()?.to_lowercase())
}

/// File name in lower case, like `code.exe`: what the settings keep.
pub fn program_in_front() -> Option<String> {
    // SAFETY: no arguments.
    program_of(unsafe { GetForegroundWindow() })
}

/// The programs with a window on screen, front to back, without repeats.
pub fn programs_with_windows() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for found in visible(Scope::Everything) {
        if let Some(name) = program_of(found.window).filter(|name| !names.contains(name)) {
            names.push(name);
        }
    }
    names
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
        match CreateMutexW(None, false, w!("Local\\KeyleapResident")) {
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => false,
        }
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub fn starts_with_windows() -> bool {
    // SAFETY: strings that outlive the call; only the presence is asked.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            &HSTRING::from(APP_NAME),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    }
    .is_ok()
}

/// For this person only: no administrator needed.
pub fn set_starts_with_windows(on: bool, resident: &Path) -> bool {
    let name = HSTRING::from(APP_NAME);
    let command: Vec<u16> = format!("\"{}\"\0", resident.display()).encode_utf16().collect();
    // SAFETY: strings that outlive the calls, and a length in bytes.
    unsafe {
        if on {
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
