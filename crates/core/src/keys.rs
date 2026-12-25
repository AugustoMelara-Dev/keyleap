//! Keys as the session understands them, after the keyboard layout had its say.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The key that carries this letter, `a` to `z`, whatever it types in the
    /// current layout: labels work the same on a Cyrillic keyboard.
    Letter(char),
    Escape,
    Enter,
    Backspace,
    Tab,
    Space,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Other,
}

/// Modifiers pressed since labels appeared. The ones still held from the
/// shortcut that opened them do not count: they mean nothing here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
}

/// What the keyboard layout makes of a physical key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    Modifier(Modifier),
    Key { code: Code, text: Option<char> },
}

/// What was typed never leaves memory, and printing a key does not show it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: Code,
    /// The character it types in the current layout, if any.
    pub text: Option<char>,
    pub modifiers: Modifiers,
    /// Auto-repeat of a key that is being held.
    pub repeat: bool,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(a key)")
    }
}

impl Key {
    pub fn letter(letter: char) -> Self {
        Key {
            text: Some(letter),
            ..Key::of(Code::Letter(letter))
        }
    }

    pub fn of(code: Code) -> Self {
        Key {
            code,
            text: None,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    pub fn with(self, modifiers: Modifiers) -> Self {
        Key { modifiers, ..self }
    }
}
