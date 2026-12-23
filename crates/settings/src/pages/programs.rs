//! The programs where the shortcuts stay off.

use keyleap_core::geometry::Rect;
use keyleap_core::raster::Font;

use super::{LEFT, RIGHT};
use crate::copy::{self, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, PROGRAM_ROWS, Touch};

const TOP: i32 = 76;
const ROW: i32 = 38;

pub fn controls(state: &State) -> Vec<Control> {
    let mut all: Vec<Control> = Vec::new();
    for (row, (index, file)) in state.programs_shown().enumerate() {
        let place = Rect::sized(LEFT, TOP + row as i32 * ROW, RIGHT - LEFT, ROW - 8);
        let off = state.config.excluded.contains(file);
        all.push(Control::check(Id::Program(index), place, state.title_of(file), off).in_group(row));
    }
    let pages = state.program_pages();
    if pages > 1 {
        let name = copy::more_programs(state.tongue(), state.program_page + 1, pages);
        let top = TOP + PROGRAM_ROWS as i32 * ROW + 6;
        let place = Rect::sized(LEFT, top, 224, 36);
        all.push(Control::button(Id::MorePrograms, place, name));
    }
    all
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    if state.programs.is_empty() {
        let quiet = pen.quiet();
        let place = Rect::new(LEFT, TOP, RIGHT, TOP + 24);
        pen.left(quiet, place, say(state.tongue(), copy::NO_PROGRAMS));
    }
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    if control.id == Id::MorePrograms {
        return pen.button(control.place, &control.name, touch);
    }
    let quiet = pen.quiet();
    let aside = say(state.tongue(), copy::STAYS_OFF);
    let mut words = control.place;
    if control.checked {
        let left = words.right - quiet.width(aside) - 4;
        pen.ring(control.place, touch);
        pen.left(quiet, Rect { left, ..words }, aside);
        words.right = left - 12;
    }
    // A name can be as long as its author likes.
    let name = shorten(pen, &control.name, words.width() - 40);
    let checked = Touch {
        focus: touch.focus && !control.checked,
        ..touch
    };
    pen.check_box(words, control.checked, &name, checked);
}

fn shorten(pen: &Pen<'_, '_>, name: &str, room: i32) -> String {
    let style = pen.style(Font::Text, 16, pen.colors.ink);
    if style.width(name) <= room {
        return name.to_owned();
    }
    let mut short = name.to_owned();
    while !short.is_empty() && style.width(&format!("{short}…")) > room {
        short.pop();
    }
    format!("{short}…")
}
