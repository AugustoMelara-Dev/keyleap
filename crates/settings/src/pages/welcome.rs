//! The first run: three real clicks on this very window.

use keyleap_core::geometry::Rect;
use keyleap_core::raster::Font;

use super::{SIZE, quieter};
use crate::copy::{self, PRACTICE, STEPS, say};
use crate::keycaps;
use crate::pen::Pen;
use crate::state::{State, Trouble, Welcome};
use crate::view::{Control, Id, PRACTICES, Touch};

const LEFT: i32 = 64;
const RIGHT: i32 = SIZE.0 - 64;
const KEYS: i32 = 168;
const KEYS_HEIGHT: i32 = 56;
const KEYS_ROOM: i32 = 280;
const BUTTONS: i32 = 254;
const BOTTOM: i32 = 380;
/// Labels go to the left of what they name: this is their room.
const GAP: i32 = 56;

fn progress(state: &State) -> (Welcome, bool) {
    let welcome = state.welcome.clone().unwrap_or_default();
    let ready = welcome.count() == PRACTICES;
    (welcome, ready)
}

fn keys(state: &State) -> Vec<String> {
    let shortcut = state.config.shortcuts[0];
    let names = shortcut.map(|s| keycaps::names(s, state.tongue(), state.system.signs));
    names.unwrap_or_default()
}

fn after_keys(state: &State) -> i32 {
    LEFT + keycaps::width(&keys(state), KEYS_HEIGHT, KEYS_ROOM) + 24
}

/// What stops the person, and where on the line it is said.
fn problem(state: &State) -> Option<(i32, String)> {
    let tongue = state.tongue();
    match state.trouble()? {
        Trouble::Starting => None,
        Trouble::NotRunning => Some((LEFT, copy::not_running(tongue))),
        Trouble::Paused => Some((LEFT, copy::paused(tongue))),
        Trouble::Taken => Some((after_keys(state), say(tongue, copy::TAKEN).to_owned())),
    }
}

pub fn controls(state: &State) -> Vec<Control> {
    let tongue = state.tongue();
    let (welcome, ready) = progress(state);
    let (first, second) = STEPS[welcome.count()];
    let mut said = format!("{} {}", say(tongue, first), say(tongue, second));
    if !ready && let Some(shortcut) = state.config.shortcuts[0] {
        let keys = keycaps::spoken(shortcut, tongue, state.system.signs);
        said = format!("{said} {keys}. {}", say(tongue, copy::THEN_TYPE));
    }
    let mut all = vec![Control::text(Id::Heading, Rect::new(LEFT, 40, RIGHT, 144), said)];
    let width = (RIGHT - LEFT - GAP * 2) / 3;
    for (i, name) in PRACTICE.into_iter().enumerate() {
        let place = Rect::sized(LEFT + i as i32 * (width + GAP), BUTTONS, width, 72);
        all.push(Control {
            enabled: !welcome.done[i],
            ..Control::button(Id::Practice(i), place, say(tongue, name))
        });
    }
    let fix = match state.trouble() {
        Some(Trouble::NotRunning) => Some(say(tongue, copy::START_IT).to_owned()),
        Some(Trouble::Taken) => state.alternative().map(|next| {
            let keys = keycaps::sentence(next, tongue, state.system.signs);
            copy::use_instead(tongue, &keys)
        }),
        _ => None,
    };
    if let Some(name) = fix {
        let (left, text) = problem(state).unwrap_or_default();
        let end = left + 26 + Font::Text.width(&text, 14.0).ceil() as i32;
        let width = Font::Text.width(&name, 16.0).ceil() as i32 + 32;
        let place = Rect::sized(end + 24, KEYS + (KEYS_HEIGHT - 40) / 2, width, 40);
        all.push(Control::button(Id::Fix, place, name));
    }
    let bottom = Rect::sized(LEFT, BOTTOM, width, 44);
    if ready {
        all.push(Control::button(Id::Finish, bottom, say(tongue, copy::FINISH)));
        let place = Rect::sized(bottom.right + GAP, BOTTOM + 6, 240, 32);
        let on = state.system.starts_with_windows;
        all.push(Control::check(
            Id::StartUp,
            place,
            say(tongue, copy::START_UP),
            on,
        ));
    } else {
        // The word starts where everything else does.
        let word = Font::Text.width(say(tongue, copy::SKIP), 14.0).ceil() as i32;
        let place = Rect::sized(LEFT - 12, BOTTOM + 6, word + 24, 32);
        all.push(Control::button(Id::Skip, place, say(tongue, copy::SKIP)));
    }
    all
}

pub fn draw(state: &State, pen: &mut Pen<'_, '_>) {
    let tongue = state.tongue();
    let (welcome, ready) = progress(state);
    let quiet = pen.style(Font::Body, 16, pen.colors.second);
    let row = |left: i32| Rect::new(left, KEYS, RIGHT, KEYS + KEYS_HEIGHT);
    let trouble = state.trouble();
    if matches!(trouble, None | Some(Trouble::Taken)) {
        let room = Rect::sized(LEFT, KEYS, KEYS_ROOM, KEYS_HEIGHT);
        // Already pressed: what matters now is a letter.
        let mut colors = *pen.colors;
        if state.showing && !ready {
            (colors.ink, colors.border) = (colors.second, colors.divider);
        }
        let mut pen = Pen {
            canvas: &mut *pen.canvas,
            colors: &colors,
            ..*pen
        };
        keycaps::draw(&mut pen, room, &keys(state), !state.showing || ready, false);
    }
    if let Some((left, text)) = problem(state) {
        pen.warning(row(left), &text);
    } else if trouble == Some(Trouble::Starting) {
        pen.left(quiet, row(LEFT), say(tongue, copy::STARTING));
    } else {
        let help = match (ready, state.showing) {
            (true, _) => copy::REMEMBER,
            (false, true) => copy::NOW_TYPE,
            (false, false) => copy::THEN_TYPE,
        };
        let style = if state.showing && !ready {
            pen.plain()
        } else {
            quiet
        };
        pen.left(style, row(after_keys(state)), say(tongue, help));
    }
    if welcome.by_hand {
        let place = Rect::new(LEFT, BUTTONS + 86, RIGHT, BUTTONS + 106);
        pen.warning(place, say(tongue, copy::BY_HAND));
    }
}

pub fn draw_control(state: &State, pen: &mut Pen<'_, '_>, control: &Control, touch: Touch) {
    let place = control.place;
    let c = *pen.colors;
    let (welcome, _) = progress(state);
    match control.id {
        Id::Heading => {
            let tongue = state.tongue();
            let (first, second) = STEPS[welcome.count()];
            let top = Rect::new(place.left, place.top, place.right, place.top + 48);
            let below = Rect::new(place.left, place.top + 48, place.right, place.top + 96);
            let ink = pen.style(Font::Title, 40, c.ink);
            pen.left(ink, top, say(tongue, first));
            let quiet = pen.style(quieter(pen), 40, c.second);
            pen.left(quiet, below, say(tongue, second));
        }
        Id::Practice(i) if welcome.done[i] => {
            // Done is behind: what is left to press weighs more.
            pen.outlined(place, c.background, c.divider, 1);
            let style = pen.style(Font::Text, 20, c.second);
            let wide = style.width(&control.name) + 32;
            let left = place.left + (place.width() - wide) / 2;
            let middle = place.center().y;
            pen.check_mark(Rect::sized(left, middle - 11, 22, 22), c.second);
            let words = Rect {
                left: left + 32,
                ..place
            };
            pen.left(style, words, &control.name);
        }
        Id::Practice(_) => {
            pen.choice(place, false, touch);
            let style = pen.style(Font::Text, 20, c.ink);
            pen.centered(style, place, &control.name);
        }
        Id::Fix | Id::Finish => pen.main_button(place, &control.name, touch),
        Id::StartUp => {
            pen.check_box(place, control.checked, &control.name, touch);
        }
        _ => pen.link(place, &control.name, touch),
    }
}
