//! The icon of the programs and of the installer.

use tagleap_core::paint::{DARK, Mark, icon};
use tagleap_core::raster::{Canvas, plate};

use crate::png;

/// From the title bar at 100 % to the largest tile in Explorer.
pub const SIZES: [i32; 7] = [16, 20, 24, 32, 48, 64, 256];

/// The dark label with the white line that labels have on screen. The tray can
/// ask for the opposite of the taskbar; a file cannot, and without the line the
/// plate would disappear on a dark one.
pub fn draw(size: i32) -> Vec<u32> {
    let mut pixels = vec![0; (size * size) as usize];
    let mut canvas = Canvas {
        width: size,
        height: size,
        pixels: &mut pixels,
    };
    icon(&mut canvas, size, Mark::On, &DARK);
    // The same outline as the core, minus itself a little smaller.
    let (s, unit) = (size as f32, size as f32 / 16.0);
    let line = (unit * 0.75).round().max(1.0);
    let (cut, radius) = ((6.5 * unit).round(), 2.5 * unit);
    let outer = plate(0.0, 0.0, s, s, cut, radius);
    let mut hole = plate(
        line,
        line,
        s - line,
        s - line,
        cut - line * 0.586,
        (radius - line).max(0.0),
    );
    hole.reverse();
    canvas.fill(&[outer, hole], DARK.line);
    pixels
}

/// One picture of an icon as Windows stores it, in a file or in a program.
/// PNG from 64 up; the small ones stay as plain pixels, which everything reads.
pub fn image(size: i32) -> Vec<u8> {
    let pixels = draw(size);
    if size >= 64 {
        return png::encode(size as u32, size as u32, &pixels);
    }
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend(size.to_le_bytes());
    // Twice as high: the colours and then a mask.
    out.extend((size * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0; 24]);
    let rows = pixels.chunks_exact(size as usize).rev();
    out.extend(rows.flatten().flat_map(|&pixel| png::straight(pixel)));
    // The mask is for screens without transparency. Rows of whole 32 bits.
    for row in pixels.chunks_exact(size as usize).rev() {
        let mut bits = vec![0u8; (size as usize).div_ceil(32) * 4];
        for (x, pixel) in row.iter().enumerate() {
            bits[x / 8] |= u8::from(pixel >> 24 < 128) << (7 - x % 8);
        }
        out.extend(bits);
    }
    out
}

/// What every picture says of itself in the list at the start. The size is one
/// byte, and 256 is written as zero.
pub fn entry(size: i32, bytes: usize) -> Vec<u8> {
    let mut out = vec![size as u8, size as u8, 0, 0];
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend((bytes as u32).to_le_bytes());
    out
}

/// The start of an icon with all our sizes.
pub fn header() -> Vec<u8> {
    [0, 1, SIZES.len() as u16]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect()
}

/// A whole `.ico` file.
pub fn file() -> Vec<u8> {
    let images = SIZES.map(image);
    let mut out = header();
    let mut from = 6 + 16 * SIZES.len();
    for (&size, image) in SIZES.iter().zip(&images) {
        out.extend(entry(size, image.len()));
        out.extend((from as u32).to_le_bytes());
        from += image.len();
    }
    out.extend(images.concat());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(data: &[u8], at: usize) -> usize {
        u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn every_size_is_where_the_list_says() {
        let file = file();
        assert_eq!(&file[..6], [0, 0, 1, 0, 7, 0]);
        let mut end = 6 + 16 * SIZES.len();
        for (i, size) in SIZES.iter().enumerate() {
            let entry = &file[6 + 16 * i..22 + 16 * i];
            assert_eq!(entry[0] as i32, size % 256);
            let (length, from) = (word(entry, 8), word(entry, 12));
            assert_eq!(from, end);
            end += length;
            let image = &file[from..end];
            if *size < 64 {
                assert_eq!((word(image, 0), word(image, 4) as i32), (40, *size));
                let mask = (*size as usize).div_ceil(32) * 4 * *size as usize;
                assert_eq!(length, 40 + (size * size * 4) as usize + mask);
            } else {
                assert!(image.starts_with(b"\x89PNG"));
            }
        }
        assert_eq!(end, file.len());
    }

    #[test]
    fn it_shows_on_a_dark_and_on_a_light_taskbar() {
        for size in SIZES {
            let pixels = draw(size);
            let at = |x: i32, y: i32| pixels[(y * size + x) as usize] & 0xFF_FFFF;
            let middle = size * 3 / 4;
            assert_eq!(at(middle, 0), DARK.line.0, "{size}: light line");
            let inside = size - 1 - (size / 8).max(2);
            assert_eq!(at(inside, inside), DARK.plate.0, "{size}: dark plate");
            assert_eq!(at(0, 0), DARK.accent.0, "{size}: pink corner");
        }
    }
}
