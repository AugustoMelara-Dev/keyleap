//! Everything the resident says, in both languages.

use crate::config::Language;
use crate::name::APP_NAME;
use crate::session::{Notice, Refusal};

/// A language the app speaks, once `Auto` has been settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tongue {
    #[default]
    English,
    Spanish,
}

impl Tongue {
    /// `system` is what Windows uses, like `es-HN`.
    pub fn choose(language: Language, system: &str) -> Self {
        match language {
            Language::Spanish => Tongue::Spanish,
            Language::Auto if system.starts_with("es") => Tongue::Spanish,
            _ => Tongue::English,
        }
    }
}

pub fn notice(tongue: Tongue, notice: Notice) -> String {
    let (english, spanish) = match notice {
        Notice::NothingFound => (
            "Nothing to click here. Try the grid.",
            "No hay nada para tocar acá. Probá la cuadrícula.",
        ),
        Notice::AppNotAnswering | Notice::Refused(Refusal::TimedOut) => {
            ("That app is not answering.", "Esa app no responde.")
        }
        Notice::Refused(Refusal::Moved) => (
            "It moved, so nothing was clicked.",
            "Se movió, así que no se tocó nada.",
        ),
        Notice::Refused(Refusal::Gone) => (
            "It is gone, so nothing was clicked.",
            "Ya no está, así que no se tocó nada.",
        ),
        Notice::Refused(Refusal::Covered) => (
            "Something covers it, so nothing was clicked.",
            "Algo lo tapa, así que no se tocó nada.",
        ),
        Notice::Refused(Refusal::Elevated) => {
            return match tongue {
                Tongue::English => format!("This app runs as administrator. {APP_NAME} can't click it."),
                Tongue::Spanish => format!("Esta app corre como administrador. {APP_NAME} no puede tocarla."),
            };
        }
        Notice::KeyboardUnavailable => (
            "Windows did not lend us the keyboard. Try again.",
            "Windows no nos prestó el teclado. Probá otra vez.",
        ),
    };
    match tongue {
        Tongue::English => english,
        Tongue::Spanish => spanish,
    }
    .to_owned()
}

/// The tray menu, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Pause,
    Resume,
    Settings,
    Exit,
}

pub fn menu(tongue: Tongue, item: MenuItem) -> &'static str {
    let (english, spanish) = match item {
        MenuItem::Pause => ("Pause", "Pausar"),
        MenuItem::Resume => ("Resume", "Reanudar"),
        MenuItem::Settings => ("Settings", "Ajustes"),
        MenuItem::Exit => ("Exit", "Salir"),
    };
    match tongue {
        Tongue::English => english,
        Tongue::Spanish => spanish,
    }
}

/// When the pointer rests on the tray icon. `taken` are the shortcuts another
/// program keeps for itself.
pub fn tray(tongue: Tongue, paused: bool, taken: &[String]) -> String {
    let state = match (tongue, paused, taken) {
        (Tongue::English, true, _) => "paused".to_owned(),
        (Tongue::Spanish, true, _) => "en pausa".to_owned(),
        (Tongue::English, _, []) => "on".to_owned(),
        (Tongue::Spanish, _, []) => "encendida".to_owned(),
        (Tongue::English, ..) => format!("another program uses {}", taken.join(", ")),
        (Tongue::Spanish, ..) => format!("otro programa usa {}", taken.join(", ")),
    };
    format!("{APP_NAME}: {state}")
}

pub fn keep_going(tongue: Tongue) -> &'static str {
    match tongue {
        Tongue::English => "Keep clicking. Esc to stop",
        Tongue::Spanish => "Seguí tocando. Esc para salir",
    }
}

pub fn search_hint(tongue: Tongue) -> &'static str {
    match tongue {
        Tongue::English => "Type a name",
        Tongue::Spanish => "Escribí un nombre",
    }
}

pub fn no_match(tongue: Tongue) -> &'static str {
    match tongue {
        Tongue::English => "Not found",
        Tongue::Spanish => "No está",
    }
}

pub fn scroll_hint(tongue: Tongue) -> &'static str {
    match tongue {
        Tongue::English => "J K to scroll, D U by half a page, Esc to stop",
        Tongue::Spanish => "J K para mover, D U media página, Esc para salir",
    }
}
