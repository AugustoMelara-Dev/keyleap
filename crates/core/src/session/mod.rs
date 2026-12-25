//! What happens between pressing the shortcut and the click.
//!
//! The session never blocks and never touches Windows: it takes events and the
//! current time, and answers with effects. The one rule behind all of it: the
//! click goes to the element that showed the label, or it does not happen.

mod labels;
mod types;

pub use types::*;

use crate::geometry::{Rect, Screen};
use crate::grid::Grid;
use crate::keys::{Code, Key};
use crate::labels::Labeler;
use crate::layout::Layout;
use crate::target::{Target, TargetId};
use labels::{Labels, Outcome};

enum State {
    Idle,
    Reading {
        scope: Scope,
        purpose: Purpose,
        search: bool,
        keep_going: bool,
        /// Nobody pressed the shortcut: the click before this one led here.
        after_click: bool,
        until: u64,
    },
    Labels(Box<Labels>),
    Grid {
        grid: Grid,
        typed: String,
    },
    Scroll {
        target: TargetId,
        area: Rect,
        /// The key that chose it, until it comes up.
        held: Option<Code>,
    },
    Clicking {
        until: u64,
        again: Option<Scope>,
    },
}

pub struct Session {
    settings: Settings,
    screens: Vec<Screen>,
    state: State,
    turn: Turn,
}

impl Session {
    /// `settings.alphabet` must be one that `Labeler::new` accepts.
    pub fn new(settings: Settings, screens: Vec<Screen>) -> Self {
        Session {
            settings,
            screens,
            state: State::Idle,
            turn: Turn(0),
        }
    }

    pub fn configure(&mut self, settings: Settings, screens: Vec<Screen>) {
        self.settings = settings;
        self.screens = screens;
    }

    /// True when labels, grid or search are on screen: the only time the
    /// keyboard may be captured.
    pub fn is_showing(&self) -> bool {
        matches!(
            self.state,
            State::Labels(_) | State::Grid { .. } | State::Scroll { .. }
        )
    }

    /// The one that the last click opened, that nobody asked letters for.
    pub fn reads_a_menu(&self) -> bool {
        matches!(
            self.state,
            State::Reading {
                scope: Scope::Opened,
                keep_going: false,
                ..
            }
        )
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.state, State::Idle)
    }

    /// When `Tick` has to arrive, if nothing else does before.
    pub fn deadline(&self) -> Option<u64> {
        match self.state {
            State::Reading { until, .. } | State::Clicking { until, .. } => Some(until),
            _ => None,
        }
    }

    pub fn view(&self) -> View<'_> {
        match &self.state {
            State::Idle | State::Reading { .. } | State::Clicking { .. } => View::Nothing,
            State::Labels(l) => match &l.query {
                Some(query) => View::Search {
                    entries: &l.entries,
                    query,
                },
                None => View::Labels {
                    entries: &l.entries,
                    typed: &l.typed,
                    keep_going: l.keep_going,
                },
            },
            State::Grid { grid, typed } => View::Grid(GridView {
                area: grid.area(),
                block: grid.block(),
                path: grid.letters(),
                cells: grid.cells(),
                typed,
            }),
            State::Scroll { area, .. } => View::Scroll { area: *area },
        }
    }

    pub fn handle(&mut self, now: u64, event: Event) -> Vec<Effect> {
        match event {
            Event::Activate { what, screen } => self.activate(now, what, screen),
            Event::Found { turn, targets, last } if turn == self.turn => self.found(targets, last),
            Event::ReadFailed { turn, why } if turn == self.turn => self.read_failed(why),
            Event::Clicked { turn } if turn == self.turn => self.clicked(now),
            // Nothing has happened since that click was over.
            Event::MenuOpened { turn } if turn.0.wrapping_add(1) == self.turn.0 => self.menu_opened(now),
            Event::ClickRefused { turn, why } if turn == self.turn => match self.state {
                State::Clicking { .. } => self.close(Some(Notice::Refused(why))),
                _ => Vec::new(),
            },
            Event::Found { .. }
            | Event::ReadFailed { .. }
            | Event::Clicked { .. }
            | Event::MenuOpened { .. }
            | Event::ClickRefused { .. } => Vec::new(),
            Event::Key(key) => self.key(now, key),
            Event::ScreenChanged => match &self.state {
                // Something came to the front meanwhile: read that instead.
                &State::Reading { scope, purpose, .. } => {
                    self.turn.0 = self.turn.0.wrapping_add(1);
                    vec![Effect::Read {
                        turn: self.turn,
                        scope,
                        purpose,
                    }]
                }
                State::Labels(labels) if labels.keep_going => {
                    let scope = labels.scope;
                    // The keys still to come were for the ones that are gone.
                    if labels.is_half_typed() {
                        return self.close(Some(Notice::Refused(Refusal::Moved)));
                    }
                    self.read_instead(scope, now)
                }
                State::Labels(_) | State::Grid { .. } | State::Scroll { .. } => self.close(None),
                // A click often changes the window: that is its job.
                State::Clicking { .. } | State::Idle => Vec::new(),
            },
            Event::WindowMoved => match self.state {
                // The keys were for the labels: say why they are gone.
                State::Labels(ref labels) if !labels.keep_going => {
                    self.close(Some(Notice::Refused(Refusal::Moved)))
                }
                _ => self.handle(now, Event::ScreenChanged),
            },
            Event::CaptureLost(why) if self.is_showing() => self.close(Some(why)),
            Event::CaptureLost(_) => Vec::new(),
            Event::Tick => self.tick(now),
            Event::Stop => self.close(None),
        }
    }

    fn activate(&mut self, now: u64, what: Activation, screen: Rect) -> Vec<Effect> {
        let mut effects = self.close(None);
        self.turn.0 = self.turn.0.wrapping_add(1);
        let (scope, purpose, search) = match what {
            Activation::Labels(scope) => (scope, Purpose::Click, false),
            Activation::Search => (Scope::ActiveWindow, Purpose::Click, true),
            Activation::Scroll => (Scope::ActiveWindow, Purpose::Scroll, false),
            Activation::Grid => {
                let scale = self
                    .screens
                    .iter()
                    .find(|s| s.area == screen)
                    .map_or(100, |s| s.scale);
                let room = self.settings.label_size(2, scale);
                let grid = Grid::new(screen, &self.settings.alphabet, room);
                self.state = State::Grid {
                    grid,
                    typed: String::new(),
                };
                effects.extend([Effect::WatchEscape(true), Effect::Capture(true), Effect::Draw]);
                return effects;
            }
        };
        self.state = State::Reading {
            scope,
            purpose,
            search,
            keep_going: false,
            after_click: false,
            until: now + READ_LIMIT_MS,
        };
        effects.extend([
            Effect::WatchEscape(true),
            Effect::Read {
                turn: self.turn,
                scope,
                purpose,
            },
        ]);
        effects
    }

    fn found(&mut self, targets: Vec<Target>, last: bool) -> Vec<Effect> {
        match &mut self.state {
            State::Labels(labels) if !labels.complete => {
                labels.complete = last;
                let before = labels.entries.len();
                labels.add(targets, last, &self.settings, &self.screens);
                if labels.entries.len() == before {
                    Vec::new()
                } else {
                    vec![Effect::Draw]
                }
            }
            &mut State::Reading {
                scope,
                purpose,
                search,
                keep_going,
                after_click,
                ..
            } => {
                let Ok(labeler) = Labeler::new(&self.settings.alphabet) else {
                    return self.close(None);
                };
                let mut labels = Labels {
                    scope,
                    purpose,
                    entries: Vec::new(),
                    labeler,
                    layout: Layout::default(),
                    typed: String::new(),
                    query: None,
                    keep_going,
                    complete: last,
                };
                labels.add(targets, last, &self.settings, &self.screens);
                if labels.entries.is_empty() {
                    return if last {
                        self.close((keep_going || !after_click).then_some(Notice::NothingFound))
                    } else {
                        Vec::new()
                    };
                }
                if purpose == Purpose::Scroll && last && labels.entries.len() == 1 {
                    let only = &labels.entries[0].target;
                    self.state = State::Scroll {
                        target: only.id,
                        area: only.rect,
                        held: None,
                    };
                } else {
                    if search {
                        labels.search(String::new());
                    }
                    self.state = State::Labels(Box::new(labels));
                }
                vec![Effect::Capture(true), Effect::Draw]
            }
            _ => Vec::new(),
        }
    }

    fn read_failed(&mut self, why: Refusal) -> Vec<Effect> {
        match &mut self.state {
            // Nobody asked for the letters of a menu, so nobody misses them.
            State::Reading {
                after_click: true,
                keep_going: false,
                ..
            } => self.close(None),
            State::Reading { .. } => self.close(Some(match why {
                Refusal::TimedOut => Notice::AppNotAnswering,
                other => Notice::Refused(other),
            })),
            State::Labels(labels) => {
                labels.complete = true;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn clicked(&mut self, now: u64) -> Vec<Effect> {
        let State::Clicking { again, .. } = self.state else {
            return Vec::new();
        };
        match again {
            Some(scope) => self.read_again(scope, true, now + READ_LIMIT_MS),
            None => self.close(None),
        }
    }

    fn menu_opened(&mut self, now: u64) -> Vec<Effect> {
        match &self.state {
            State::Idle => {
                let mut effects = vec![Effect::WatchEscape(true)];
                effects.extend(self.read_again(Scope::Opened, false, now + READ_LIMIT_MS));
                effects
            }
            State::Reading { keep_going: true, .. } => {
                self.read_again(Scope::Opened, true, now + READ_LIMIT_MS)
            }
            State::Labels(labels) if labels.keep_going && !labels.is_half_typed() => {
                self.read_instead(Scope::Opened, now)
            }
            _ => Vec::new(),
        }
    }

    /// Between two clicks in a row: new letters in place of the ones on screen.
    fn read_instead(&mut self, scope: Scope, now: u64) -> Vec<Effect> {
        let mut effects = self.close(None);
        effects.push(Effect::WatchEscape(true));
        effects.extend(self.read_again(scope, true, now + READ_LIMIT_MS));
        effects
    }

    fn read_again(&mut self, scope: Scope, keep_going: bool, until: u64) -> Vec<Effect> {
        self.turn.0 = self.turn.0.wrapping_add(1);
        self.state = State::Reading {
            scope,
            purpose: Purpose::Click,
            search: false,
            keep_going,
            after_click: true,
            until,
        };
        vec![Effect::Read {
            turn: self.turn,
            scope,
            purpose: Purpose::Click,
        }]
    }

    fn tick(&mut self, now: u64) -> Vec<Effect> {
        match self.state {
            State::Reading { until, .. } if now >= until => self.read_failed(Refusal::TimedOut),
            State::Clicking { until, .. } if now >= until => {
                self.close(Some(Notice::Refused(Refusal::TimedOut)))
            }
            _ => Vec::new(),
        }
    }

    /// Back to idle, undoing exactly what is in place.
    fn close(&mut self, notice: Option<Notice>) -> Vec<Effect> {
        let mut effects = Vec::new();
        match std::mem::replace(&mut self.state, State::Idle) {
            State::Idle => {}
            State::Reading { .. } | State::Clicking { .. } => {
                effects.extend([Effect::Abandon, Effect::WatchEscape(false)]);
            }
            State::Labels(_) | State::Scroll { .. } => {
                effects.extend([Effect::Capture(false), Effect::Clear, Effect::Abandon]);
                effects.push(Effect::WatchEscape(false));
            }
            State::Grid { .. } => {
                effects.extend([Effect::Capture(false), Effect::Clear, Effect::WatchEscape(false)]);
            }
        }
        // Whatever was on its way is now too late.
        self.turn.0 = self.turn.0.wrapping_add(1);
        effects.extend(notice.map(Effect::Tell));
        effects
    }

    fn key(&mut self, now: u64, key: Key) -> Vec<Effect> {
        if key.code == Code::Escape {
            return self.close(None);
        }
        match &mut self.state {
            State::Scroll { held, .. } if key.repeat && *held == Some(key.code) => Vec::new(),
            State::Scroll { target, held, .. } => {
                *held = None;
                scroll_key(*target, key).into_iter().collect()
            }
            _ if key.repeat && key.code != Code::Backspace => Vec::new(),
            State::Labels(labels) => match labels.key(key) {
                Outcome::Nothing => Vec::new(),
                Outcome::Redraw => vec![Effect::Draw],
                Outcome::Chosen(index, how) => self.choose(now, index, how, key.code),
            },
            State::Grid { grid, typed } => {
                let mut point = None;
                match key.code {
                    Code::Letter(letter) => {
                        typed.push(letter);
                        if grid.cells().iter().any(|cell| cell.label == *typed) {
                            point = grid.choose(typed);
                            typed.clear();
                        } else if !grid.cells().iter().any(|cell| cell.label.starts_with(&*typed)) {
                            typed.pop();
                            return Vec::new();
                        }
                    }
                    Code::Backspace if typed.pop().is_none() && !grid.back() => return Vec::new(),
                    Code::Backspace => {}
                    Code::Space | Code::Enter => point = Some(grid.point_of(typed)),
                    _ => return Vec::new(),
                }
                let Some(point) = point else {
                    return vec![Effect::Draw];
                };
                self.turn.0 = self.turn.0.wrapping_add(1);
                self.state = State::Clicking {
                    until: now + CLICK_LIMIT_MS,
                    again: None,
                };
                vec![
                    Effect::Capture(false),
                    Effect::Clear,
                    Effect::ClickAt {
                        turn: self.turn,
                        point,
                        how: Click::from_modifiers(key.modifiers),
                    },
                ]
            }
            State::Idle | State::Reading { .. } | State::Clicking { .. } => Vec::new(),
        }
    }

    fn choose(&mut self, now: u64, index: usize, how: Click, held: Code) -> Vec<Effect> {
        let State::Labels(labels) = &self.state else {
            return Vec::new();
        };
        let (target, area) = (labels.entries[index].target.id, labels.entries[index].target.rect);
        if labels.purpose == Purpose::Scroll {
            self.state = State::Scroll {
                target,
                area,
                held: Some(held),
            };
            return vec![Effect::Draw];
        }
        // The menu it came from is gone after this click.
        let scope = match labels.scope {
            Scope::Opened => Scope::ActiveWindow,
            other => other,
        };
        let again = labels.keep_going.then_some(scope);
        self.turn.0 = self.turn.0.wrapping_add(1);
        self.state = State::Clicking {
            until: now + CLICK_LIMIT_MS,
            again,
        };
        vec![
            Effect::Capture(false),
            Effect::Clear,
            Effect::Click {
                turn: self.turn,
                target,
                how,
            },
        ]
    }
}

fn scroll_key(target: TargetId, key: Key) -> Option<Effect> {
    use {Amount::*, Direction::*};
    let (direction, amount) = match key.code {
        Code::Letter('j') | Code::Down => (Down, Line),
        Code::Letter('k') | Code::Up => (Up, Line),
        Code::Letter('h') | Code::Left => (Left, Line),
        Code::Letter('l') | Code::Right => (Right, Line),
        Code::Letter('d') | Code::PageDown | Code::Space => (Down, HalfPage),
        Code::Letter('u') | Code::PageUp => (Up, HalfPage),
        Code::Letter('g') if key.modifiers.shift => (Down, ToEnd),
        Code::Letter('g') | Code::Home => (Up, ToEnd),
        Code::End => (Down, ToEnd),
        _ => return None,
    };
    Some(Effect::Scroll {
        target,
        direction,
        amount,
    })
}

#[cfg(test)]
mod tests;
