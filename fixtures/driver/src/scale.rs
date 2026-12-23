//! Changes the display scale, as the slider in Settings does.
//!
//! Windows has no public call for it. Settings uses two requests of
//! `DisplayConfig*DeviceInfo` that are not in the headers, -3 to ask and -4 to
//! set, known for years and used by several open tools. If one day they stop
//! working, this says so and the check is skipped, never passed.

use keyleap_core::geometry::Screen;
use windows::Win32::Devices::Display::*;

use crate::hands::wait;

const PERCENT: [i32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];

/// Steps in `PERCENT`, counted from the one Windows recommends.
#[repr(C)]
#[derive(Default)]
struct Asked {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    least: i32,
    current: i32,
    most: i32,
}

#[repr(C)]
#[derive(Default)]
struct Change {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    step: i32,
}

/// Puts back the scale there was.
pub struct Scaled {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    before: i32,
}

impl Drop for Scaled {
    fn drop(&mut self) {
        change(self.header, self.before);
    }
}

fn change(header: DISPLAYCONFIG_DEVICE_INFO_HEADER, step: i32) -> i32 {
    let mut request = Change { header, step };
    request.header.r#type = DISPLAYCONFIG_DEVICE_INFO_TYPE(-4);
    request.header.size = size_of::<Change>() as u32;
    // SAFETY: the packet starts with its header, which says its size.
    unsafe { DisplayConfigSetDeviceInfo((&raw const request).cast()) }
}

/// The first active display.
fn display() -> Option<DISPLAYCONFIG_DEVICE_INFO_HEADER> {
    let (mut paths, mut modes) = (0, 0);
    // SAFETY: the arrays have the lengths Windows asked for, and outlive the calls.
    let first = unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes)
            .ok()
            .ok()?;
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path.as_mut_ptr(),
            &mut modes,
            mode.as_mut_ptr(),
            None,
        )
        .ok()
        .ok()?;
        *path.first()?
    };
    Some(DISPLAYCONFIG_DEVICE_INFO_HEADER {
        adapterId: first.sourceInfo.adapterId,
        id: first.sourceInfo.id,
        ..Default::default()
    })
}

fn main_scale() -> Option<i32> {
    let screens: Vec<Screen> = keyleap_win::screens(100);
    screens.first().map(|screen| screen.scale)
}

pub fn set(percent: i32) -> Result<Scaled, String> {
    let header = display().ok_or("Windows describes no display")?;
    let mut asked = Asked {
        header,
        ..Default::default()
    };
    asked.header.r#type = DISPLAYCONFIG_DEVICE_INFO_TYPE(-3);
    asked.header.size = size_of::<Asked>() as u32;
    // SAFETY: the packet starts with its header, which says its size.
    let answer = unsafe { DisplayConfigGetDeviceInfo((&raw mut asked).cast()) };
    if answer != 0 {
        return Err(format!(
            "Windows does not say which scales it has, error {answer}"
        ));
    }
    let wanted = PERCENT
        .iter()
        .position(|&p| p == percent)
        .ok_or("no such scale")?;
    let step = wanted as i32 + asked.least;
    if step > asked.most {
        return Err("this display is too small for that scale".into());
    }
    let guard = Scaled {
        header,
        before: asked.current,
    };
    let answer = change(header, step);
    if answer != 0 {
        return Err(format!("Windows refused, error {answer}"));
    }
    wait(5000, || (main_scale() == Some(percent)).then_some(()))
        .map(|()| guard)
        .ok_or("Windows said yes and nothing changed".into())
}
