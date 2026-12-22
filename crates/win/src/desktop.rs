//! Windows, as the core asks for it.

use keyleap_core::config::Shortcut;
use keyleap_core::front::Platform;
use keyleap_core::geometry::{Point, Screen};
use keyleap_core::keys::{Meaning, Modifiers};
use keyleap_core::paint::{Mark, Palette};
use keyleap_core::session::{Amount, Click, Direction, Notice, Purpose, Scope, Turn, View};
use keyleap_core::target::TargetId;
use keyleap_core::words;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::Result;

use crate::host::{Mailbox, Watch, end_message_later, open_mailbox};
use crate::keyboard::{self, Hook};
use crate::mouse;
use crate::overlay::{Look, Overlay};
use crate::reader::Reader;
use crate::tray::Tray;
use crate::windows_list::screen_under_foreground;

pub struct Desktop {
    window: HWND,
    reader: Reader,
    hook: Option<Hook>,
    watch: Option<Watch>,
    overlay: Overlay,
    /// The window in front when the labels were asked for.
    front: HWND,
    shortcuts: usize,
    telling: bool,
    tray: Tray,
}

impl Desktop {
    pub fn new(look: Look) -> Result<Self> {
        let Mailbox { window, answer } = open_mailbox()?;
        Ok(Desktop {
            window,
            reader: Reader::new(answer),
            hook: None,
            watch: None,
            overlay: Overlay::new(look),
            front: HWND::default(),
            shortcuts: 0,
            telling: false,
            tray: Tray::new(window),
        })
    }

    /// Replaces the system shortcuts. Returns which ones another program has.
    pub fn set_shortcuts(&mut self, shortcuts: &[Option<Shortcut>]) -> Vec<usize> {
        for id in 0..self.shortcuts {
            keyboard::unregister(self.window, id as i32);
        }
        self.shortcuts = shortcuts.len();
        let wanted = shortcuts.iter().enumerate();
        wanted
            .filter_map(|(id, shortcut)| Some((id, shortcut.as_ref()?)))
            .filter(|&(id, shortcut)| !keyboard::register(self.window, id as i32, shortcut))
            .map(|(id, _)| id)
            .collect()
    }

    pub fn set_look(&mut self, look: Look) {
        self.overlay.look = look;
    }

    pub fn screens(&self) -> &[Screen] {
        &self.overlay.look.screens
    }

    pub fn show_in_tray(&mut self, mark: Mark, palette: &Palette, tip: &str) {
        self.tray.show(mark, palette, tip);
    }

    /// The message has been up long enough.
    pub fn end_message(&mut self) {
        if self.telling {
            self.telling = false;
            self.overlay.clear();
        }
    }

    /// Whether the window in front is still the one that was read.
    pub fn front_is_the_same(&self) -> bool {
        // SAFETY: no arguments.
        self.front == unsafe { GetForegroundWindow() }
    }

    fn remember_front(&mut self) {
        // SAFETY: no arguments.
        self.front = unsafe { GetForegroundWindow() };
    }
}

impl Platform for Desktop {
    fn read(&mut self, turn: Turn, scope: Scope, purpose: Purpose) {
        self.remember_front();
        mouse::hide_shortcut_from_menus();
        self.reader.read(turn, scope, purpose);
    }

    fn abandon(&mut self) {
        self.reader.abandon();
    }

    fn watch_escape(&mut self, on: bool) {
        keyboard::watch_escape(self.window, on);
    }

    fn hook(&mut self, on: bool) -> bool {
        // Always a new one: Windows removes a slow hook without telling us.
        self.hook = None;
        self.watch = None;
        if on {
            self.remember_front();
            mouse::hide_shortcut_from_menus();
            self.hook = Hook::install();
            self.watch = Some(Watch::start(self.front));
        }
        self.hook.is_some()
    }

    fn held_keys(&mut self) -> Vec<u32> {
        keyboard::held_keys()
    }

    fn meaning(&mut self, key: u32, scan: u32, modifiers: Modifiers) -> Meaning {
        keyboard::meaning(key, scan, modifiers)
    }

    fn draw(&mut self, view: &View<'_>) {
        self.telling = false;
        self.overlay.draw(view);
    }

    fn clear(&mut self) {
        self.overlay.clear();
    }

    fn click(&mut self, turn: Turn, target: TargetId, how: Click) {
        self.reader.click(turn, target, how);
    }

    fn click_at(&mut self, turn: Turn, point: Point, how: Click) {
        self.reader.click_at(turn, point, how);
    }

    fn scroll(&mut self, target: TargetId, direction: Direction, amount: Amount) {
        self.reader.scroll(target, direction, amount);
    }

    fn tell(&mut self, notice: Notice) {
        let screen = screen_under_foreground();
        let screens = self.screens();
        let here = screens.iter().find(|s| s.area == screen).or(screens.first());
        if let Some(&here) = here {
            let text = words::notice(self.overlay.look.tongue, notice);
            self.overlay.message(&text, here);
            self.telling = true;
            end_message_later(self.window);
        }
    }
}
