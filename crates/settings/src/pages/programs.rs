//! In which programs the shortcuts work: the switch says that they do.

use tagleap_core::geometry::Rect;
use tagleap_core::raster::Font;

use super::{LEFT, RIGHT};
use crate::copy::{self, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, PROGRAM_ROWS, Touch};

const TOP: i32 = 78;
const ROW: i32 = 40;
/// Less than its row: the line between two of them has to stay in sight.
const HEIGHT: i32 = 28;
const ICON: i32 = 24;
const NAME_LEFT: i32 = ICON + 12;
/// The switch, and what separates it from the name.
const SWITCH: i32 = 44 + 24;

pub fn controls(state: &State) -> Vec<Control> {
    let mut all: Vec<Control> = Vec::new();
    for (row, (index, file)) in state.programs_shown().enumerate() {
        let place = Rect::sized(LEFT, TOP + row as i32 * ROW, RIGHT - LEFT, HEIGHT);
        let works = !state.config.excluded.contains(file);
        // A lone one would be a shortcut that turns the switch.
        let name = state.title_of(file).replace('&', "&&");
        all.push(Control::check(Id::Program(index), place, name, works).in_group(row));
    }
    let pages = state.program_pages();
    if pages > 1 {
        let name = copy::more_programs(state.tongue(), state.program_page + 1, pages);
        let top = TOP + PROGRAM_ROWS as i32 * ROW + 8;
        let place = Rect::sized(LEFT, top, 224, 36);
        all.push(Control::button(Id::MorePrograms, place, name));
    }
    all
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    for row in 1..state.programs_shown().count() as i32 {
        let divider = pen.colors.divider;
        let top = TOP + row * ROW - (ROW - HEIGHT) / 2;
        pen.rule(Rect::sized(LEFT, top, RIGHT - LEFT, 0), divider);
    }
    let (top, said) = match state.programs.len() {
        0 => (TOP, copy::NO_PROGRAMS),
        1..=PROGRAM_ROWS => (TOP + state.programs.len() as i32 * ROW + 12, copy::ONLY_OPEN),
        _ => return,
    };
    let quiet = pen.quiet();
    pen.left(
        quiet,
        Rect::new(LEFT, top, RIGHT, top + 24),
        say(state.tongue(), said),
    );
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    if control.id == Id::MorePrograms {
        return pen.button(control.place, &control.name, touch);
    }
    // A name can be as long as its author likes.
    let name = shorten(
        pen,
        &control.name.replace("&&", "&"),
        control.place.width() - NAME_LEFT - SWITCH,
    );
    let mut colors = *pen.colors;
    if !control.checked {
        colors.ink = colors.second;
    }
    let mut pen = Pen {
        canvas: &mut *pen.canvas,
        colors: &colors,
        ..*pen
    };
    let place = control.place;
    pen.switch(place, control.checked, touch);
    let icon = Rect::sized(place.left, place.top + (place.height() - ICON) / 2, ICON, ICON);
    let file = match control.id {
        Id::Program(index) => state.programs.get(index),
        _ => None,
    };
    match file.and_then(|file| state.icons.get(file)) {
        Some(found) => pen.icon(icon, found),
        // Not open, or without one: its first letter keeps the column.
        None => {
            let first: String = name.chars().take(1).collect();
            pen.outlined(icon, colors.background, colors.divider, 1);
            pen.centered(
                pen.style(Font::Text, 14, colors.second),
                icon,
                &first.to_uppercase(),
            );
        }
    }
    let words = Rect::new(
        place.left + NAME_LEFT,
        place.top,
        place.right - SWITCH,
        place.bottom,
    );
    pen.left(pen.plain(), words, &name);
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
