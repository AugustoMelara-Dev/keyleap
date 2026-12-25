//! The five shortcuts: click one and press the new one.

use keyleap_core::geometry::Rect;
use keyleap_core::raster::Font;

use super::{LEFT, RIGHT};
use crate::copy::{self, ACTIONS, say};
use crate::keycaps;
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, Touch};

const TOP: i32 = 66;
const ROW: i32 = 76;
const KEYS: i32 = 256;
const WORDS: i32 = LEFT + KEYS + 20;
const SWITCH: i32 = 88;

fn row(index: usize) -> Rect {
    Rect::new(
        LEFT,
        TOP + index as i32 * ROW,
        RIGHT,
        TOP + (index as i32 + 1) * ROW,
    )
}

pub fn controls(state: &State) -> Vec<Control> {
    let tongue = state.tongue();
    let mut all = Vec::new();
    for (i, shortcut) in state.config.shortcuts.iter().enumerate() {
        let r = row(i);
        let (name, help) = ACTIONS[i];
        let (name, help) = (say(tongue, name), say(tongue, help));
        let said = match state.note_of(i) {
            _ if state.recording == Some(i) => say(tongue, copy::RECORDING).to_owned(),
            Some(note) => copy::note(tongue, note),
            None => help.to_owned(),
        };
        let keys = shortcut.map_or_else(
            || say(tongue, copy::OFF).to_owned(),
            |shortcut| keycaps::spoken(shortcut, tongue, state.system.signs),
        );
        let place = Rect::sized(LEFT, r.top + (ROW - 40) / 2, KEYS, 40);
        all.push(Control::button(
            Id::Shortcut(i),
            place,
            format!("{name}: {keys}. {said}"),
        ));
        let act = if shortcut.is_some() {
            copy::TURN_OFF
        } else {
            copy::TURN_ON
        };
        let act = say(tongue, act);
        // The word ends where the page does; the box around it, a bit later.
        let width = Font::Text.width(act, 14.0).ceil() as i32 + 24;
        let place = Rect::sized(RIGHT + 12 - width, r.top + (ROW - 32) / 2, width, 32);
        all.push(Control::button(Id::Switch(i), place, format!("{act}: {name}")));
    }
    all
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    let tongue = state.tongue();
    for (i, &(name, help)) in ACTIONS.iter().enumerate() {
        let r = row(i);
        if i > 0 {
            let divider = pen.colors.divider;
            pen.rule(Rect::sized(LEFT, r.top, r.width(), 0), divider);
        }
        let right = RIGHT - SWITCH - 12;
        let above = Rect::new(WORDS, r.top + 14, right, r.top + 36);
        let below = Rect::new(WORDS, r.top + 40, right, r.top + 60);
        let style = pen.plain();
        pen.left(style, above, say(tongue, name));
        let quiet = pen.quiet();
        match state.note_of(i) {
            Some(note) => pen.warning(below, &copy::note(tongue, note)),
            None if state.recording == Some(i) => {
                pen.left(quiet, below, say(tongue, copy::RECORDING_HELP));
            }
            None => {
                pen.left(quiet, below, say(tongue, help));
            }
        }
    }
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    let tongue = state.tongue();
    let place = control.place;
    match control.id {
        Id::Shortcut(i) => {
            let c = *pen.colors;
            if state.recording == Some(i) {
                // Pink: the next key acts here.
                pen.outlined(place, c.field, c.accent, 3);
                let style = pen.plain();
                return pen.centered(style, place, say(tongue, copy::RECORDING));
            }
            pen.ring(place, touch);
            match state.config.shortcuts[i] {
                Some(shortcut) => {
                    let names = keycaps::names(shortcut, tongue, state.system.signs);
                    keycaps::draw(pen, place, &names, touch.hover, touch.pressed);
                }
                None => {
                    let style = crate::pen::Style {
                        color: c.second,
                        ..pen.plain()
                    };
                    if touch.hover {
                        pen.outlined(place, c.field, c.ink, 1);
                        pen.centered(style, place, say(tongue, copy::OFF));
                    } else {
                        pen.left(style, place, say(tongue, copy::OFF));
                    }
                }
            }
        }
        Id::Switch(i) => {
            let on = state.config.shortcuts[i].is_some();
            let act = if on { copy::TURN_OFF } else { copy::TURN_ON };
            pen.link(place, say(tongue, act), touch);
        }
        _ => {}
    }
}
