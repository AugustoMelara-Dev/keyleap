//! Pixels on their way to a canvas of the page.

use keyleap_core::geometry::Rect;
use keyleap_core::lens::Picture as Under;
use keyleap_core::paint::{self, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, Mark, Palette};
use keyleap_core::raster::Canvas;
use keyleap_core::scene::Scene;
use wasm_bindgen::Clamped;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub struct Picture {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pixels: Vec<u32>,
}

#[wasm_bindgen]
impl Picture {
    /// Red, green, blue and alpha, one byte each: what `ImageData` takes.
    pub fn bytes(self) -> Clamped<Vec<u8>> {
        // The core multiplies colours by their alpha; the canvas wants them whole.
        let whole = |pixel: u32| {
            let alpha = pixel >> 24;
            let color = |shift: u32| match alpha {
                0 => 0,
                _ => ((((pixel >> shift) & 255) * 255 + alpha / 2) / alpha).min(255) as u8,
            };
            [color(16), color(8), color(0), alpha as u8]
        };
        Clamped(self.pixels.into_iter().flat_map(whole).collect())
    }
}

impl Picture {
    pub fn new(place: Rect, draw: impl FnOnce(&mut Canvas<'_>)) -> Self {
        let (width, height) = (place.width(), place.height());
        let mut pixels = vec![0; (width * height) as usize];
        draw(&mut Canvas {
            width,
            height,
            pixels: &mut pixels,
        });
        Picture {
            left: place.left,
            top: place.top,
            width,
            height,
            pixels,
        }
    }

    pub fn of(scene: &Scene, palette: &Palette, under: Option<Under<'_>>) -> Self {
        let place = scene.bounds();
        Picture::new(place, |canvas| {
            scene.draw(canvas, (place.left, place.top), palette, under)
        })
    }

    pub fn label(text: &str, typed: usize, scale: i32, palette: &Palette) -> Self {
        let scaled = |pixels: i32| (pixels * scale + 50) / 100;
        let width = scaled(LABEL_PADDING) * 2 + scaled(LETTER_WIDTH) * text.len() as i32;
        let place = Rect::sized(0, 0, width, scaled(LABEL_HEIGHT));
        Picture::new(place, |canvas| {
            paint::label(canvas, place, text, typed, scale, palette)
        })
    }

    pub fn icon(size: i32, palette: &Palette) -> Self {
        Picture::new(Rect::sized(0, 0, size, size), |canvas| {
            paint::icon(canvas, size, Mark::On, palette)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyleap_core::raster::Color;

    #[test]
    fn half_covered_pixels_keep_their_colour() {
        let half = Picture::new(Rect::sized(0, 0, 1, 1), |canvas| {
            let left = vec![(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)];
            canvas.fill(&[left], Color(0xFF3D85));
        });
        let bytes = half.bytes();
        assert_eq!(bytes[3], 128);
        for (byte, wanted) in bytes.iter().zip([0xFFu8, 0x3D, 0x85]) {
            assert!(byte.abs_diff(wanted) <= 1, "{bytes:?}");
        }
    }
}
