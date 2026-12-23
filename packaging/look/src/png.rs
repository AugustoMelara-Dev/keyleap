//! Pictures as PNG. Only what we draw: 8 bits, with transparency, no filters.

/// `pixels` are premultiplied `0xAARRGGBB`, as the core leaves them.
pub fn encode(width: u32, height: u32, pixels: &[u32]) -> Vec<u8> {
    let mut rows = Vec::with_capacity(pixels.len() * 4 + height as usize);
    for row in pixels.chunks_exact(width as usize) {
        rows.push(0);
        rows.extend(row.iter().flat_map(|&pixel| {
            let [blue, green, red, alpha] = straight(pixel);
            [red, green, blue, alpha]
        }));
    }
    let mut header = Vec::with_capacity(13);
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&rows, 9);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Blue, green, red and alpha, with the colour as it was before blending.
pub fn straight(pixel: u32) -> [u8; 4] {
    let alpha = pixel >> 24;
    let whole = |shift: u32| {
        let value = (pixel >> shift) & 255;
        (value * 255 + alpha / 2).checked_div(alpha).unwrap_or(0).min(255) as u8
    };
    [whole(0), whole(8), whole(16), alpha as u8]
}

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(name);
    out.extend(data);
    let sum = crc(&out[start..]);
    out.extend(sum.to_be_bytes());
}

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| {
            (sum >> 1) ^ (0xEDB8_8320 * (sum & 1))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_is_the_one_everybody_uses() {
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        // Every PNG ends with these bytes.
        let mut out = Vec::new();
        chunk(&mut out, b"IEND", &[]);
        assert_eq!(out, b"\0\0\0\0IEND\xAE\x42\x60\x82");
    }

    #[test]
    fn colours_come_back_from_blending() {
        assert_eq!(straight(0xFF16_171A), [0x1A, 0x17, 0x16, 0xFF]);
        assert_eq!(straight(0x8080_8080), [255, 255, 255, 128]);
        assert_eq!(straight(0), [0; 4]);
    }

    #[test]
    fn the_pixels_survive_the_trip() {
        let png = encode(2, 1, &[0xFFFF_3D85, 0]);
        let length = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&png[41..41 + length]).unwrap();
        assert_eq!(rows, [0, 0xFF, 0x3D, 0x85, 0xFF, 0, 0, 0, 0]);
    }
}
