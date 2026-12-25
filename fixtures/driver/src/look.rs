//! Changes the colours of Windows, only while the guard lives.

use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, w};

use crate::hands::pause;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Light,
    Dark,
    Contrast,
}

/// Goes back to light when dropped.
pub struct Changed(Look);

impl Drop for Changed {
    fn drop(&mut self) {
        if self.0 == Look::Contrast {
            contrast(false);
        }
        apps_are_light(true);
    }
}

impl Look {
    pub fn name(self) -> &'static str {
        match self {
            Look::Light => "light",
            Look::Dark => "dark",
            Look::Contrast => "contrast",
        }
    }

    pub fn start(self) -> Changed {
        let back = Changed(self);
        match self {
            Look::Light => apps_are_light(true),
            Look::Dark => apps_are_light(false),
            Look::Contrast => contrast(true),
        }
        back
    }
}

fn contrast(on: bool) {
    let mut scheme: Vec<u16> = "High Contrast Black\0".encode_utf16().collect();
    let mut value = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        dwFlags: if on {
            HCF_HIGHCONTRASTON
        } else {
            Default::default()
        },
        lpszDefaultScheme: PWSTR(scheme.as_mut_ptr()),
    };
    // SAFETY: `value` carries its size, and with its text outlives the call.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_SETHIGHCONTRAST,
            value.cbSize,
            Some((&raw mut value).cast()),
            SPIF_SENDCHANGE,
        )
    };
    pause(3000);
}

fn apps_are_light(light: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let value = if light { "1" } else { "0" };
    let _ = std::process::Command::new("reg")
        .args([
            "add",
            key,
            "/v",
            "AppsUseLightTheme",
            "/t",
            "REG_DWORD",
            "/d",
            value,
            "/f",
        ])
        .stdout(std::process::Stdio::null())
        .status();
    // SAFETY: a message with a time limit and a text that never goes away.
    unsafe {
        let what = LPARAM(w!("ImmersiveColorSet").0 as isize);
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            what,
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
    pause(700);
}
