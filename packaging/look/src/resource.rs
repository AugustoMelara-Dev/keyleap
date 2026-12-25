//! A compiled resource file (`.res`): a list of blocks, each with a header that
//! says its type, its number and its language. The layout is RESOURCEHEADER and
//! VS_VERSIONINFO in the Windows documentation.

use tagleap_core::name::APP_NAME;

use crate::{VERSION, icon, manifest};

const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;
const VERSION_INFO: u16 = 16;
const MANIFEST: u16 = 24;

const NEUTRAL: u16 = 0;
const AMERICAN: u16 = 0x0409;
const UNICODE: u16 = 1200;

/// Everything a program of ours carries.
pub fn program(file: &str, description: &str) -> Vec<u8> {
    // Linkers tell a `.res` file by this empty block.
    let mut out = Vec::new();
    add(&mut out, 0, 0, NEUTRAL, &[]);
    let mut group = icon::header();
    for (number, size) in (1u16..).zip(icon::SIZES) {
        let image = icon::image(size);
        add(&mut out, ICON, number, NEUTRAL, &image);
        group.extend(icon::entry(size, image.len()));
        group.extend(number.to_le_bytes());
    }
    add(&mut out, GROUP_ICON, 1, NEUTRAL, &group);
    add(&mut out, VERSION_INFO, 1, AMERICAN, &details(file, description));
    add(&mut out, MANIFEST, 1, NEUTRAL, manifest::text(VERSION).as_bytes());
    out
}

fn add(out: &mut Vec<u8>, kind: u16, number: u16, language: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    // 0xFFFF: a number follows, not a name.
    for part in [0xFFFF, kind, 0xFFFF, number, 0, 0, 0, language, 0, 0, 0, 0] {
        out.extend(part.to_le_bytes());
    }
    out.extend(data);
    pad(out);
}

fn pad(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

/// What Explorer shows under Properties, Details.
fn details(file: &str, description: &str) -> Vec<u8> {
    let [a, b, c, d] = manifest::numbers(VERSION).map(u32::from);
    let number = [a << 16 | b, c << 16 | d];
    let fixed = [
        0xFEEF_04BD,
        0x0001_0000,
        number[0],
        number[1],
        number[0],
        number[1],
        0x3F,
        0,
        // Windows, a program, nothing more to say.
        0x0004_0004,
        1,
        0,
        0,
        0,
    ];
    let fixed: Vec<u8> = fixed.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let texts = [
        ("CompanyName", APP_NAME),
        ("FileDescription", description),
        ("FileVersion", VERSION),
        ("InternalName", file),
        ("LegalCopyright", concat!(env!("CARGO_PKG_LICENSE"), " License")),
        ("OriginalFilename", file),
        ("ProductName", APP_NAME),
        ("ProductVersion", VERSION),
    ];
    let texts = texts.map(|(key, value)| {
        let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let bytes: Vec<u8> = value.iter().flat_map(|u| u.to_le_bytes()).collect();
        block(key, 1, value.len(), &bytes, &[])
    });
    let table = block(&format!("{AMERICAN:04X}{UNICODE:04X}"), 1, 0, &[], &texts);
    let pair: Vec<u8> = [AMERICAN, UNICODE].iter().flat_map(|n| n.to_le_bytes()).collect();
    let translation = block("Translation", 0, pair.len(), &pair, &[]);
    let children = [
        block("StringFileInfo", 1, 0, &[], &[table]),
        block("VarFileInfo", 1, 0, &[], &[translation]),
    ];
    block("VS_VERSION_INFO", 0, fixed.len(), &fixed, &children)
}

/// Length, length of the value, type, key, value and what hangs from it.
fn block(key: &str, kind: u16, length: usize, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend((length as u16).to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    pad(&mut out);
    out.extend(value);
    for child in children {
        pad(&mut out);
        out.extend(child);
    }
    let total = out.len() as u16;
    out[..2].copy_from_slice(&total.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type, number and data of each block, as a linker walks them.
    fn walk(mut file: &[u8]) -> Vec<(u16, u16, &[u8])> {
        let mut found = Vec::new();
        while !file.is_empty() {
            let half = |at: usize| u16::from_le_bytes([file[at], file[at + 1]]);
            let length = half(0) as usize | (half(2) as usize) << 16;
            assert_eq!(half(4), 32);
            let end = 32 + length;
            found.push((half(10), half(14), &file[32..end]));
            file = &file[end.next_multiple_of(4)..];
        }
        found
    }

    #[test]
    fn a_linker_finds_every_part() {
        let file = program("a.exe", "A");
        let blocks = walk(&file);
        assert_eq!(blocks[0], (0, 0, &[][..]));
        let kinds: Vec<u16> = blocks.iter().map(|b| b.0).collect();
        assert_eq!(kinds, [0, 3, 3, 3, 3, 3, 3, 3, 14, 16, 24]);
        let group = blocks[8].2;
        assert_eq!(group.len(), 6 + 14 * icon::SIZES.len());
        for (i, block) in blocks[1..8].iter().enumerate() {
            let entry = &group[6 + 14 * i..20 + 14 * i];
            assert_eq!(
                u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize,
                block.2.len()
            );
            assert_eq!(u16::from_le_bytes([entry[12], entry[13]]), block.1);
        }
    }

    #[test]
    fn the_details_say_who_we_are() {
        let details = details("a.exe", "Does something");
        assert_eq!(
            u16::from_le_bytes([details[0], details[1]]) as usize,
            details.len()
        );
        let wide: Vec<u8> = "Does something"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(details.windows(wide.len()).any(|w| w == wide));
        // The fixed part starts on a multiple of four after the key.
        assert_eq!(details[40..44], 0xFEEF_04BDu32.to_le_bytes());
    }
}
