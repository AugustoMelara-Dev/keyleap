//! Every word of the window, in both languages.

use tagleap_core::config::{Language, Theme};
use tagleap_core::name::APP_NAME;
use tagleap_core::words::Tongue;

use crate::state::Note;
use crate::view::Section;

/// Picks one of a pair: English, Spanish.
pub type Pair = (&'static str, &'static str);

pub fn say(tongue: Tongue, (english, spanish): Pair) -> &'static str {
    match tongue {
        Tongue::English => english,
        Tongue::Spanish => spanish,
    }
}

/// With the mnemonic marked.
pub fn section(section: Section) -> Pair {
    match section {
        Section::Shortcuts => ("&Shortcuts", "&Atajos"),
        Section::Labels => ("&Labels", "&Etiquetas"),
        Section::Programs => ("&Programs", "&Programas"),
        Section::Windows => ("&Windows", "&Windows"),
    }
}

pub fn heading(section: Section) -> (Pair, Pair) {
    match section {
        Section::Shortcuts => (
            ("Shortcuts.", "Atajos."),
            (
                "Click one and press the new keys.",
                "Tocá uno y presioná las teclas nuevas.",
            ),
        ),
        Section::Labels => (
            ("Labels.", "Etiquetas."),
            ("Every change shows up here.", "Cada cambio se ve acá."),
        ),
        Section::Programs => (
            ("Programs.", "Programas."),
            (
                "Turn off the ones to leave alone.",
                "Apagá los que quedan sin atajos.",
            ),
        ),
        Section::Windows => (
            ("Windows.", "Windows."),
            ("Startup, language and privacy.", "Inicio, idioma y privacidad."),
        ),
    }
}

pub const UNSAVED: Pair = ("Not saved: the disk said no.", "Sin guardar: el disco no dejó.");

/// In the order of `ACTIVATIONS`: what it is and what it does.
pub const ACTIONS: [(Pair, Pair); 5] = [
    (
        ("Labels in this window", "Etiquetas en esta ventana"),
        (
            "Letters on everything you can click",
            "Letras sobre todo lo que se puede tocar",
        ),
    ),
    (
        ("Labels everywhere", "Etiquetas en todos lados"),
        (
            "Every window and the taskbar",
            "Cada ventana y la barra de tareas",
        ),
    ),
    (
        ("Search by name", "Buscar por nombre"),
        (
            "Type part of a name and press Enter",
            "Escribí parte del nombre y Enter",
        ),
    ),
    (
        ("Grid", "Cuadrícula"),
        (
            "Reach any point of the screen",
            "Llegá a cualquier punto de la pantalla",
        ),
    ),
    (
        ("Scroll", "Desplazar"),
        ("Move the page with J and K", "Mové la página con J y K"),
    ),
];

pub const RECORDING: Pair = ("Press the new keys", "Presioná las teclas");
pub const RECORDING_HELP: Pair = ("Esc keeps the one you had", "Esc deja el que tenías");
pub const OFF: Pair = ("Off", "Apagado");
pub const TURN_OFF: Pair = ("Turn off", "Apagar");
pub const TURN_ON: Pair = ("Turn on", "Encender");

pub fn note(tongue: Tongue, note: Note) -> String {
    let pair = match note {
        Note::NeedsModifier => ("Add Ctrl, Alt or Win to it.", "Sumale Ctrl, Alt o Win."),
        Note::Reserved => (
            "Windows and your apps need that one.",
            "Windows y tus apps usan ese.",
        ),
        Note::UsedHere(index) => {
            let name = say(tongue, ACTIONS[index].0);
            return match tongue {
                Tongue::English => format!("Already used: {name}."),
                Tongue::Spanish => format!("Ya lo usás: {name}."),
            };
        }
        Note::Taken => (
            "Another program has it. Try another.",
            "Otro programa lo usa. Probá otro.",
        ),
    };
    say(tongue, pair).to_owned()
}

pub const AT_FIRST: Pair = ("At first", "Al aparecer");
pub fn after_typing(tongue: Tongue, letter: &str) -> String {
    match tongue {
        Tongue::English => format!("After typing {letter}"),
        Tongue::Spanish => format!("Al escribir {letter}"),
    }
}
/// Windows gives its file name in English in every language.
pub const EXPLORER: Pair = ("File Explorer", "Explorador de archivos");
/// Short words that any app has.
pub const SAMPLES: [Pair; 3] = [("Save", "Abrir"), ("Send", "Copiar"), ("Open", "Pegar")];

pub const LETTERS: Pair = ("Letters", "Letras");
pub const SIZE: Pair = ("Size", "Tamaño");
pub const THEME: Pair = ("Theme", "Tema");
pub const THREE_AT_LEAST: Pair = ("Three is the minimum.", "Tres es el mínimo.");

pub fn letters_in_use(tongue: Tongue, count: usize) -> String {
    match tongue {
        Tongue::English => format!("{count} in use. More letters, shorter labels."),
        Tongue::Spanish => format!("{count} en uso. Más letras, etiquetas más cortas."),
    }
}

pub fn theme(theme: Theme) -> Pair {
    match theme {
        Theme::Auto => ("Auto", "Auto"),
        Theme::Light => ("Light", "Claras"),
        Theme::Dark => ("Dark", "Oscuras"),
    }
}

pub const AUTO_THEME: Pair = (
    "Auto: dark in light mode, light in dark mode.",
    "Auto: oscuras en modo claro, claras en modo oscuro.",
);

pub const CONTRAST_THEME: Pair = (
    "Your contrast theme sets the colours of the labels.",
    "Tu tema de contraste decide los colores.",
);

pub const NO_PROGRAMS: Pair = (
    "Nothing is open. Open a program and come back.",
    "No hay nada abierto. Abrí un programa y volvé.",
);
pub const ONLY_OPEN: Pair = (
    "Missing one? Open it and it will show up here.",
    "¿Falta uno? Abrilo y aparece acá.",
);

pub fn more_programs(tongue: Tongue, page: usize, pages: usize) -> String {
    match tongue {
        Tongue::English => format!("More programs ({page} of {pages})"),
        Tongue::Spanish => format!("Más programas ({page} de {pages})"),
    }
}

pub const START_UP: Pair = ("Start with Windows", "Iniciar con Windows");
pub const START_UP_HELP: Pair = (
    "The shortcuts are ready when you sign in",
    "Los atajos están listos apenas entrás",
);
pub fn version(tongue: Tongue) -> String {
    let word = match tongue {
        Tongue::English => "Version",
        Tongue::Spanish => "Versión",
    };
    format!("{word} {}", env!("CARGO_PKG_VERSION"))
}
pub const VERSION_HELP: Pair = (
    "Free and open source. It never updates by itself.",
    "Gratis y de código abierto. Nunca se actualiza sola.",
);
pub const LANGUAGE: Pair = ("Language", "Idioma");
pub const PRIVACY: Pair = ("Privacy", "Privacidad");
pub const PRIVACY_HELP: Pair = (
    "What you type is never saved, and nothing leaves this PC.",
    "Lo que escribís no se guarda, y nada sale de esta PC.",
);

pub fn language(language: Language) -> Pair {
    match language {
        Language::Auto => ("Same as Windows", "Igual que Windows"),
        Language::English => ("English", "English"),
        Language::Spanish => ("Español", "Español"),
    }
}

/// The first run, by how many clicks are done.
pub const STEPS: [(Pair, Pair); 4] = [
    (
        ("Click without the mouse.", "Hacé clic sin el mouse."),
        (
            "Try it three times, right here.",
            "Probalo tres veces, acá mismo.",
        ),
    ),
    (
        ("That’s one.", "Va uno."),
        ("Same keys, another button.", "Mismas teclas, otro botón."),
    ),
    (
        ("That’s two.", "Van dos."),
        ("One more and you’ve got it.", "Uno más y ya está."),
    ),
    (
        ("You know how it works.", "Ya sabés usarla."),
        ("It’s the same in your other apps.", "En tus otras apps es igual."),
    ),
];

pub const THEN_TYPE: Pair = (
    "Press them together. A letter appears next to each button.",
    "Presionalas juntas. Aparece una letra al lado de cada botón.",
);
pub const BY_HAND: Pair = (
    "That was by hand. Press the shortcut, then type the letters.",
    "Eso fue a mano. Presioná el atajo y escribí las letras.",
);
pub const PRACTICE: [Pair; 3] = [("Save", "Guardar"), ("Send", "Enviar"), ("Open", "Abrir")];
pub const NOW_TYPE: Pair = (
    "Now type the letter next to a button.",
    "Ahora escribí la letra que está al lado de un botón.",
);
pub const REMEMBER: Pair = (
    "These are the keys to remember.",
    "Estas son las teclas para recordar.",
);
pub const TAKEN: Pair = ("Another program has it.", "Otro programa lo usa.");
pub const SKIP: Pair = ("Skip", "Saltar");
pub const FINISH: Pair = ("Done", "Listo");
pub const START_IT: Pair = ("Start it", "Encenderla");
pub const STARTING: Pair = ("One second…", "Un segundo…");

pub fn not_running(tongue: Tongue) -> String {
    match tongue {
        Tongue::English => format!("{APP_NAME} is not running."),
        Tongue::Spanish => format!("{APP_NAME} no está encendida."),
    }
}

pub fn paused(tongue: Tongue) -> String {
    match tongue {
        Tongue::English => format!("{APP_NAME} is paused. Resume it from its icon next to the clock."),
        Tongue::Spanish => format!("{APP_NAME} está en pausa. Reanudala desde su ícono, al lado del reloj."),
    }
}

pub fn use_instead(tongue: Tongue, keys: &str) -> String {
    match tongue {
        Tongue::English => format!("Use {keys}"),
        Tongue::Spanish => format!("Usar {keys}"),
    }
}

#[cfg(windows)]
pub fn title(tongue: Tongue, welcome: bool) -> String {
    match (tongue, welcome) {
        (_, true) => APP_NAME.to_owned(),
        (Tongue::English, _) => format!("{APP_NAME} settings"),
        (Tongue::Spanish, _) => format!("Ajustes de {APP_NAME}"),
    }
}
