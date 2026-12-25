//! What has to do with Windows: starting with it and the language.

use tagleap_core::geometry::Rect;

use super::{LEFT, RIGHT};
use crate::copy::{self, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, LANGUAGES, Touch};

/// Like the rows of the shortcuts.
const TOP: i32 = 66;
const ROW: i32 = 76;
const CHOICE: i32 = 168;
const CHOICE_HEIGHT: i32 = 44;

fn row(index: i32) -> Rect {
    Rect::sized(LEFT, TOP + index * ROW, RIGHT - LEFT, ROW)
}

pub fn controls(state: &State) -> Vec<Control> {
    let tongue = state.tongue();
    // All of its row, with room for its ring.
    let start = row(0);
    let place = Rect::sized(start.left, start.top + 8, start.width(), ROW - 16);
    let on = state.system.starts_with_windows;
    let start = Control::check(Id::StartUp, place, say(tongue, copy::START_UP), on);
    let name = say(tongue, copy::LANGUAGE);
    let count = LANGUAGES.len() as i32;
    let languages = LANGUAGES.iter().enumerate().map(|(i, language)| {
        let left = RIGHT - (count - i as i32) * (CHOICE + 8) + 8;
        let top = row(1).top + (ROW - CHOICE_HEIGHT) / 2;
        let place = Rect::sized(left, top, CHOICE, CHOICE_HEIGHT);
        let language = say(tongue, copy::language(*language));
        (Id::Language(i), place, format!("{name}: {language}"))
    });
    let chosen = LANGUAGES.iter().position(|l| *l == state.config.language);
    std::iter::once(start)
        .chain(Control::radios(languages.collect(), chosen))
        .collect()
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    let tongue = state.tongue();
    let version = copy::version(tongue);
    // The first one is all a switch, and draws itself.
    let rows = [
        (say(tongue, copy::LANGUAGE), None),
        (say(tongue, copy::PRIVACY), Some(copy::PRIVACY_HELP)),
        (&version, Some(copy::VERSION_HELP)),
    ];
    for (i, (name, help)) in rows.into_iter().enumerate() {
        let r = row(i as i32 + 1);
        let divider = pen.colors.divider;
        pen.rule(Rect::sized(LEFT, r.top, r.width(), 0), divider);
        match help {
            Some(help) => name_and_help(pen, r.top, name, say(tongue, help)),
            None => {
                pen.left(pen.plain(), r, name);
            }
        }
    }
}

/// What the page says without a control, for who cannot see it.
pub fn spoken(state: &State) -> String {
    let tongue = state.tongue();
    let version = copy::version(tongue);
    let said = [
        say(tongue, copy::PRIVACY_HELP),
        &version,
        say(tongue, copy::VERSION_HELP),
    ];
    said.join(" ").replacen(&version, &format!("{version}."), 1)
}

fn name_and_help(pen: &mut Pen<'_, '_>, top: i32, name: &str, help: &str) {
    pen.left(pen.plain(), Rect::new(LEFT, top + 14, RIGHT, top + 36), name);
    pen.left(pen.quiet(), Rect::new(LEFT, top + 40, RIGHT, top + 60), help);
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    match control.id {
        Id::StartUp => {
            // First, because its ring paints what it goes around.
            pen.switch(control.place, control.checked, touch);
            let help = say(state.tongue(), copy::START_UP_HELP);
            name_and_help(pen, row(0).top, &control.name, help);
        }
        Id::Language(i) => {
            pen.choice(control.place, control.checked, touch);
            let name = say(state.tongue(), copy::language(LANGUAGES[i]));
            let style = pen.plain();
            pen.centered(style, control.place, name);
        }
        _ => {}
    }
}
