//! The app's own session and painter, driven by the web page instead of by
//! Windows. The page plays the part of the desktop: it lists what can be
//! clicked, clicks it, and shows the pixels this crate hands over.

mod picture;

use tagleap_core::config::Config;
use tagleap_core::geometry::{Point, Rect, Screen};
use tagleap_core::keys::{Code, Key, Modifiers};
use tagleap_core::lens::Picture as Under;
use tagleap_core::paint::{DARK, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, LIGHT, Palette};
use tagleap_core::raster::Color;
use tagleap_core::scene::Scene;
use tagleap_core::session::{
    Activation, Amount, Click, Direction, Effect, Entry, Event, Notice, Purpose, Refusal, Scope, Session,
    Settings, Turn, View,
};
use tagleap_core::target::{ForeignText, Target, TargetId};
use tagleap_core::words::{self, Tongue};
use wasm_bindgen::prelude::*;

pub use picture::Picture;

#[wasm_bindgen]
extern "C" {
    /// What `Platform` is in the app. A method must not call back into
    /// `TagLeap` before it returns: the answers come later, as events.
    pub type Page;

    #[wasm_bindgen(method)]
    fn read(this: &Page, turn: u32, scrolling: bool);
    #[wasm_bindgen(method)]
    fn draw(this: &Page);
    #[wasm_bindgen(method)]
    fn clear(this: &Page);
    #[wasm_bindgen(method)]
    fn click(this: &Page, turn: u32, target: u32, how: &str);
    #[wasm_bindgen(method, js_name = clickAt)]
    fn click_at(this: &Page, turn: u32, x: i32, y: i32, how: &str);
    /// `across` and `down` are -1, 0 or 1; `amount` is `line`, `half` or `end`.
    #[wasm_bindgen(method)]
    fn scroll(this: &Page, target: u32, across: i32, down: i32, amount: &str);
    #[wasm_bindgen(method)]
    fn tell(this: &Page, message: &str);
}

/// The page answers every request at once, so nothing here ever waits and no
/// deadline can pass.
const NOW: u64 = 0;

#[wasm_bindgen]
pub struct TagLeap {
    page: Page,
    session: Session,
    alphabet: String,
    screen: Screen,
    tongue: Tongue,
    palette: Palette,
    /// The one element whose label the page draws by itself, larger.
    apart: Option<TargetId>,
    /// What the page shows where the grid goes, to enlarge a part of it.
    under: Option<(Rect, Vec<u32>)>,
}

fn settings(alphabet: &str) -> Settings {
    Settings {
        alphabet: alphabet.to_owned(),
        label_height: LABEL_HEIGHT,
        label_padding: LABEL_PADDING,
        letter_width: LETTER_WIDTH,
    }
}

#[wasm_bindgen]
impl TagLeap {
    #[wasm_bindgen(constructor)]
    pub fn new(page: Page, language: &str) -> Self {
        let mut config = Config::default();
        // Ctrl with a letter is a middle click, and Ctrl+W closes the tab
        // before any page hears about it.
        config.alphabet.retain(|letter| letter != 'w');
        let screen = Screen {
            area: Rect::default(),
            scale: 100,
        };
        TagLeap {
            page,
            session: Session::new(settings(&config.alphabet), vec![screen]),
            alphabet: config.alphabet,
            screen,
            tongue: Tongue::choose(config.language, language),
            palette: DARK,
            apart: None,
            under: None,
        }
    }

    /// The part of the page where labels may go, in physical pixels, and how
    /// many of them make one CSS pixel, in percent.
    #[wasm_bindgen(js_name = setScreen)]
    pub fn set_screen(&mut self, left: i32, top: i32, width: i32, height: i32, scale: i32) {
        self.screen = Screen {
            area: Rect::sized(left, top, width, height),
            scale,
        };
        self.session
            .configure(settings(&self.alphabet), vec![self.screen]);
    }

    /// Dark labels stand out on a light page, and the other way round.
    #[wasm_bindgen(js_name = setTheme)]
    pub fn set_theme(&mut self, page_is_dark: bool) {
        self.palette = if page_is_dark { LIGHT } else { DARK };
    }

    /// The colours of a high contrast theme, as `0xRRGGBB`: text, background,
    /// grey text, highlight and highlight text.
    #[wasm_bindgen(js_name = setContrast)]
    pub fn set_contrast(&mut self, text: u32, back: u32, grey: u32, highlight: u32, on_highlight: u32) {
        self.palette = Palette {
            line: Color(text),
            plate: Color(back),
            letter: Color(text),
            typed: Color(grey),
            accent: Color(highlight),
            on_accent: Color(on_highlight),
            line_width: 2,
        };
    }

    /// `labels`, `search`, `grid` or `scroll`.
    pub fn activate(&mut self, what: &str) {
        let what = match what {
            "search" => Activation::Search,
            "scroll" => Activation::Scroll,
            "grid" => Activation::Grid,
            _ => Activation::Labels(Scope::ActiveWindow),
        };
        self.apart = None;
        self.under = None;
        self.handle(Event::Activate {
            what,
            screen: self.screen.area,
        });
    }

    /// What is in sight, as `ImageData` has it: call it after opening the grid.
    #[wasm_bindgen(js_name = setUnder)]
    pub fn set_under(&mut self, width: i32, height: i32, bytes: &[u8]) {
        let place = Rect::sized(self.screen.area.left, self.screen.area.top, width, height);
        let pixel = |p: &[u8]| u32::from_be_bytes([0, p[0], p[1], p[2]]);
        let pixels: Vec<u32> = bytes.chunks_exact(4).map(pixel).collect();
        let whole = pixels.len() == width.max(0) as usize * height.max(0) as usize;
        self.under = whole.then_some((place, pixels));
    }

    /// Four numbers and a name for each element; its place in the list is its
    /// id. `apart` is the id of the one the page labels by itself, or -1.
    pub fn found(&mut self, turn: u32, sides: &[i32], names: Vec<String>, apart: i32) {
        self.apart = u32::try_from(apart).ok().map(TargetId);
        let targets = sides.chunks_exact(4).zip(names).enumerate();
        let targets = targets
            .map(|(id, (side, name))| Target {
                id: TargetId(id as u32),
                rect: Rect::new(side[0], side[1], side[2], side[3]),
                name: ForeignText::new(name),
            })
            .collect();
        self.handle(Event::Found {
            turn: Turn(turn),
            targets,
            last: true,
        });
    }

    pub fn clicked(&mut self, turn: u32) {
        self.handle(Event::Clicked { turn: Turn(turn) });
    }

    /// `why` is `moved`, `gone` or `covered`.
    #[wasm_bindgen(js_name = clickRefused)]
    pub fn click_refused(&mut self, turn: u32, why: &str) {
        let why = match why {
            "moved" => Refusal::Moved,
            "gone" => Refusal::Gone,
            _ => Refusal::Covered,
        };
        self.handle(Event::ClickRefused {
            turn: Turn(turn),
            why,
        });
    }

    #[wasm_bindgen(js_name = screenChanged)]
    pub fn screen_changed(&mut self) {
        self.handle(Event::ScreenChanged);
    }

    /// A key as the browser names it. False when it means nothing here, and
    /// then it belongs to the page.
    pub fn key(&mut self, key: &str, code: &str, repeat: bool, shift: bool, ctrl: bool, alt: bool) -> bool {
        let Some(meaning) = code_of(key, code) else {
            return false;
        };
        let mut characters = key.chars();
        let text = characters.next().filter(|_| characters.next().is_none());
        self.handle(Event::Key(Key {
            code: meaning,
            text,
            modifiers: Modifiers { shift, ctrl, alt },
            repeat,
        }));
        true
    }

    #[wasm_bindgen(getter, js_name = isShowing)]
    pub fn is_showing(&self) -> bool {
        self.session.is_showing()
    }

    /// The letters that lead somewhere right now, for people without a
    /// keyboard at hand.
    #[wasm_bindgen(getter, js_name = nextLetters)]
    pub fn next_letters(&self) -> String {
        let next = |labels: &mut dyn Iterator<Item = &str>, typed: &str| {
            let mut letters = String::new();
            for letter in labels.filter_map(|l| l.strip_prefix(typed)?.chars().next()) {
                if !letters.contains(letter) {
                    letters.push(letter);
                }
            }
            letters
        };
        match self.session.view() {
            View::Labels { entries, typed, .. } => next(&mut entries.iter().map(|e| e.label.as_str()), typed),
            View::Grid(grid) => next(&mut grid.cells.iter().map(|c| c.label.as_str()), grid.typed),
            View::Scroll { .. } => "jk".into(),
            View::Search { .. } | View::Nothing => String::new(),
        }
    }

    /// What is on screen now, cropped to where there is something.
    pub fn picture(&self) -> Option<Picture> {
        let screens = [self.screen];
        let rest: Vec<Entry>;
        let view = match self.session.view() {
            View::Labels {
                entries,
                typed,
                keep_going,
            } => {
                let others = entries.iter().filter(|e| Some(e.target.id) != self.apart);
                rest = others.cloned().collect();
                View::Labels {
                    entries: &rest,
                    typed,
                    keep_going,
                }
            }
            view => view,
        };
        let scene = Scene::of(&view, &screens, self.tongue).into_iter().next()?;
        let under = self
            .under
            .as_ref()
            .map(|(area, pixels)| Under { area: *area, pixels });
        Some(Picture::of(&scene, &self.palette, under))
    }

    /// The label of the element set apart, as it is after the letters typed.
    #[wasm_bindgen(js_name = apartPicture)]
    pub fn apart_picture(&self, scale: i32) -> Option<Picture> {
        let View::Labels { entries, typed, .. } = self.session.view() else {
            return None;
        };
        let entry = entries.iter().find(|e| Some(e.target.id) == self.apart)?;
        let shown = entry.label.starts_with(typed);
        shown.then(|| self.label(&entry.label, typed.len(), scale))
    }

    /// A label on its own.
    pub fn label(&self, text: &str, typed: usize, scale: i32) -> Picture {
        Picture::label(text, typed, scale, &self.palette)
    }

    /// A notice, where the app puts them.
    pub fn message(&self, text: &str) -> Picture {
        Picture::of(&Scene::message(text, self.screen), &self.palette, None)
    }
}

impl TagLeap {
    fn handle(&mut self, event: Event) {
        for effect in self.session.handle(NOW, event) {
            self.carry_out(effect);
        }
    }

    fn carry_out(&self, effect: Effect) {
        match effect {
            Effect::Read { turn, purpose, .. } => self.page.read(turn.0, purpose == Purpose::Scroll),
            Effect::Draw => self.page.draw(),
            Effect::Clear => self.page.clear(),
            Effect::Click { turn, target, how } => self.page.click(turn.0, target.0, name_of(how)),
            Effect::ClickAt {
                turn,
                point: Point { x, y },
                how,
            } => self.page.click_at(turn.0, x, y, name_of(how)),
            Effect::Scroll {
                target,
                direction,
                amount,
            } => {
                let (across, down) = match direction {
                    Direction::Up => (0, -1),
                    Direction::Down => (0, 1),
                    Direction::Left => (-1, 0),
                    Direction::Right => (1, 0),
                };
                let amount = match amount {
                    Amount::Line => "line",
                    Amount::HalfPage => "half",
                    Amount::ToEnd => "end",
                };
                self.page.scroll(target.0, across, down, amount);
            }
            Effect::Tell(notice) => self.page.tell(&self.words(notice)),
            // The page looks at `isShowing` before it takes a key, and it
            // answers a reading before the next key can arrive.
            Effect::Capture(_) | Effect::WatchEscape(_) | Effect::Abandon => {}
        }
    }

    fn words(&self, notice: Notice) -> String {
        words::notice(self.tongue, notice)
    }
}

fn name_of(how: Click) -> &'static str {
    match how {
        Click::Left => "left",
        Click::Right => "right",
        Click::Double => "double",
        Click::Middle => "middle",
        Click::MoveOnly => "move",
    }
}

fn code_of(key: &str, code: &str) -> Option<Code> {
    let latin = |text: &str| match text.as_bytes() {
        [letter] if letter.is_ascii_alphabetic() => Some(Code::Letter(letter.to_ascii_lowercase() as char)),
        _ => None,
    };
    Some(match key {
        "Escape" => Code::Escape,
        "Enter" => Code::Enter,
        "Backspace" => Code::Backspace,
        "Tab" => Code::Tab,
        " " => Code::Space,
        "ArrowUp" => Code::Up,
        "ArrowDown" => Code::Down,
        "ArrowLeft" => Code::Left,
        "ArrowRight" => Code::Right,
        "PageUp" => Code::PageUp,
        "PageDown" => Code::PageDown,
        "Home" => Code::Home,
        "End" => Code::End,
        // On a Cyrillic keyboard the letter is the one printed on the key.
        _ => match latin(key).or_else(|| latin(code.strip_prefix("Key")?)) {
            Some(letter) => letter,
            None if key.chars().count() == 1 => Code::Other,
            None => return None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tagleap_core::config::ACTIVATIONS;

    #[test]
    fn a_letter_is_the_one_typed_or_else_the_one_on_the_key() {
        assert_eq!(code_of("S", "KeyS"), Some(Code::Letter('s')));
        assert_eq!(code_of("q", "KeyA"), Some(Code::Letter('q')));
        assert_eq!(code_of("ы", "KeyS"), Some(Code::Letter('s')));
        assert_eq!(code_of("ß", "KeyS"), Some(Code::Letter('s')));
    }

    #[test]
    fn the_page_listens_for_the_shortcuts_the_app_comes_with() {
        let config = Config::default();
        let names = ["labels", "grid", "scroll"].map(|name| {
            let index = ACTIVATIONS.iter().position(|a| a.0 == name).unwrap();
            config.shortcuts[index].unwrap().to_string()
        });
        assert_eq!(names, ["Alt+Period", "Alt+Comma", "Alt+Minus"]);
        let page = include_str!("../../js/keyboard.js");
        for name in names {
            let code = name.strip_prefix("Alt+").unwrap();
            assert!(page.contains(&format!("code: \"{code}\"")), "{code}");
        }
    }

    #[test]
    fn keys_of_the_browser_stay_with_it() {
        assert_eq!(code_of("F5", "F5"), None);
        assert_eq!(code_of("Shift", "ShiftLeft"), None);
        assert_eq!(code_of("7", "Digit7"), Some(Code::Other));
    }
}
