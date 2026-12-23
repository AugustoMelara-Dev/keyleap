//! What has to do with Windows: starting with it and the language.

use keyleap_core::geometry::Rect;

use super::{LEFT, RIGHT, group};
use crate::copy::{self, say};
use crate::pen::Pen;
use crate::state::State;
use crate::view::{Control, Id, LANGUAGES, Touch};

const START: i32 = 84;
const LANGUAGE: i32 = 172;

pub fn controls(state: &State) -> Vec<Control> {
    let tongue = state.tongue();
    let place = Rect::sized(LEFT, START, 260, 32);
    let on = state.system.starts_with_windows;
    let start = Control::check(Id::StartUp, place, say(tongue, copy::START_UP), on);
    let name = say(tongue, copy::LANGUAGE);
    let languages = LANGUAGES.iter().enumerate().map(|(i, language)| {
        let place = Rect::sized(LEFT + i as i32 * 176, LANGUAGE + 28, 168, 44);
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
    let quiet = pen.quiet();
    let help = Rect::new(LEFT + 34, START + 32, RIGHT, START + 52);
    pen.left(quiet, help, say(tongue, copy::START_UP_HELP));
    group(state, pen, LANGUAGE, RIGHT, copy::LANGUAGE, "");
    let place = Rect::new(LEFT, 436, RIGHT, 456);
    pen.left(quiet, place, say(tongue, copy::PRIVACY));
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    match control.id {
        Id::StartUp => {
            pen.check_box(control.place, control.checked, &control.name, touch);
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
