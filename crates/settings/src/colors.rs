//! The colours of the window, from docs/design.md.

use keyleap_core::paint::Palette;
use keyleap_core::raster::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub background: Color,
    pub ink: Color,
    pub second: Color,
    pub divider: Color,
    pub border: Color,
    pub field: Color,
    /// Behind a control while it is being pressed.
    pub pressed: Color,
    /// Your next key acts here.
    pub accent: Color,
    /// Around what is selected, at 100 %.
    pub selected_line: i32,
}

pub const LIGHT: Colors = Colors {
    background: Color(0xFCFCFD),
    ink: Color(0x16171A),
    second: Color(0x5E626B),
    divider: Color(0xDEE0E4),
    border: Color(0x8A8E97),
    field: Color(0xFFFFFF),
    pressed: Color(0xDEE0E4),
    accent: Color(0xFF3D85),
    selected_line: 2,
};

pub const DARK: Colors = Colors {
    background: Color(0x1B1C1F),
    ink: Color(0xF3F4F6),
    second: Color(0xA4A8B1),
    divider: Color(0x34363B),
    border: Color(0x7B7F88),
    field: Color(0x131416),
    pressed: Color(0x34363B),
    accent: Color(0xFF3D85),
    selected_line: 2,
};

/// With a contrast theme every text is window text on window: nothing depends
/// on a tone, and what is selected gets a thicker line.
pub fn contrast(palette: &Palette) -> Colors {
    Colors {
        background: palette.plate,
        ink: palette.letter,
        second: palette.letter,
        divider: palette.line,
        border: palette.line,
        field: palette.plate,
        pressed: palette.plate,
        accent: palette.accent,
        selected_line: 3,
    }
}
