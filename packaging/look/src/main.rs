//! Writes what the installer needs into a folder: the icon, the pictures and
//! `facts.iss`, with the name and the colours so that the script repeats none.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs, io};

use packaging::picture::{Picture, SCALES, THEMES, key, window};
use packaging::{VERSION, icon, png};
use tagleap_core::name::APP_NAME;

/// The icon in the uninstaller: 40 pixels at 200 %.
const MARK: u32 = 80;

fn main() -> io::Result<()> {
    let Some(folder) = env::args_os().nth(1).map(PathBuf::from) else {
        return Err(io::Error::other("tell me the folder to write in"));
    };
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("icon.ico"), icon::file())?;
    for theme in &THEMES {
        for scale in SCALES {
            let save = |name: &str, picture: Picture| {
                let name = format!("{name}-{}-{scale}.png", theme.name);
                fs::write(folder.join(name), picture.png())
            };
            save("window", window(theme, scale))?;
            save("key", key(theme, scale))?;
        }
    }
    fs::write(folder.join("facts.iss"), facts())
}

fn facts() -> String {
    let mut out = format!("#define AppName \"{APP_NAME}\"\n#define AppVersion \"{VERSION}\"\n");
    for theme in &THEMES {
        for (name, color) in [
            ("Background", theme.background),
            ("Ink", theme.ink),
            ("Second", theme.second),
            ("Divider", theme.divider),
        ] {
            let _ = writeln!(out, "#define {name}_{} \"#{:06x}\"", theme.name, color.0);
        }
    }
    // The uninstaller carries no files, so its picture travels as text.
    let picture = png::encode(MARK, MARK, &icon::draw(MARK as i32));
    let digits: String = picture.iter().map(|byte| format!("{byte:02x}")).collect();
    out.push_str("#define Mark \"");
    for (i, part) in digits.as_bytes().chunks(200).enumerate() {
        let part = String::from_utf8_lossy(part);
        let _ = write!(out, "{}'{part}'", if i > 0 { " + " } else { "" });
    }
    out.push_str("\"\n");
    out
}
