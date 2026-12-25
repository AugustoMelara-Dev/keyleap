//! Labels on screen: growing, typing and searching by name.

use super::State;
use super::types::*;
use crate::geometry::{Rect, Screen};
use crate::keys::{Code, Key};
use crate::labels::Labeler;
use crate::layout::{Layout, screen_of};
use crate::search;
use crate::target::{Target, tidy};

pub(super) struct Labels {
    pub(super) scope: Scope,
    pub(super) purpose: Purpose,
    pub(super) entries: Vec<Entry>,
    pub(super) labeler: Labeler,
    pub(super) layout: Layout,
    pub(super) typed: String,
    pub(super) query: Option<Query>,
    pub(super) keep_going: bool,
    pub(super) complete: bool,
}

pub(super) enum Outcome {
    Nothing,
    Redraw,
    Chosen(usize, Click),
}

impl Labels {
    pub(super) fn add(&mut self, targets: Vec<Target>, last: bool, settings: &Settings, screens: &[Screen]) {
        let mut targets = tidy(targets);
        targets.retain(|t| {
            !self.entries.iter().any(|e| {
                e.target.id == t.id || {
                    let shared = e.target.rect.intersect(&t.rect).area();
                    shared * 10 >= e.target.rect.area().max(t.rect.area()) * 8
                }
            })
        });
        let areas: Vec<Rect> = screens.iter().map(|s| s.area).collect();
        let texts = self.labeler.take(targets.len(), last);
        let items: Vec<_> = targets
            .iter()
            .zip(&texts)
            .map(|(t, text)| {
                let area = screen_of(t.rect.center(), &areas);
                let scale = screens.iter().find(|s| s.area == area).map_or(100, |s| s.scale);
                (t.rect, settings.label_size(text.len(), scale))
            })
            .collect();
        let places = self.layout.place(&items, &areas);
        let before = self.entries.len();
        self.entries.extend(
            targets
                .into_iter()
                .zip(texts)
                .zip(places)
                .map(|((target, label), place)| Entry { target, label, place }),
        );
        if let Some(query) = &mut self.query {
            // After the ones on screen: what Enter clicks changes only when the
            // person asks for something else.
            let late = self.entries[before..].iter().map(|e| e.target.name.as_str());
            let late = search::matches(&query.text, late);
            query.matches.extend(late.into_iter().map(|i| i + before));
        }
    }

    /// The person is in the middle of a label or of a name.
    /// With one panel there is nothing to choose.
    pub(super) fn only_panel(&self) -> Option<State> {
        let [only] = &self.entries[..] else {
            return None;
        };
        (self.purpose == Purpose::Scroll && self.complete).then_some(State::Scroll {
            target: only.target.id,
            area: only.target.rect,
            held: None,
        })
    }

    pub(super) fn is_half_typed(&self) -> bool {
        !self.typed.is_empty() || self.query.is_some()
    }

    pub(super) fn search(&mut self, text: String) {
        let matches = search::matches(&text, self.entries.iter().map(|e| e.target.name.as_str()));
        self.query = Some(Query {
            text,
            matches,
            selected: 0,
        });
    }

    pub(super) fn key(&mut self, key: Key) -> Outcome {
        if self.query.is_some() {
            return self.search_key(key);
        }
        match key.code {
            Code::Letter(letter) => {
                self.typed.push(letter);
                if let Some(index) = self.entries.iter().position(|e| e.label == self.typed) {
                    return Outcome::Chosen(index, Click::from_modifiers(key.modifiers));
                }
                if !self.entries.iter().any(|e| e.label.starts_with(&self.typed)) {
                    self.typed.pop();
                    return Outcome::Nothing;
                }
                Outcome::Redraw
            }
            Code::Backspace if self.typed.pop().is_some() => Outcome::Redraw,
            Code::Space if self.purpose == Purpose::Click => {
                self.typed.clear();
                self.search(String::new());
                Outcome::Redraw
            }
            Code::Tab if self.purpose == Purpose::Click => {
                self.keep_going = !self.keep_going;
                Outcome::Redraw
            }
            _ => Outcome::Nothing,
        }
    }

    fn search_key(&mut self, key: Key) -> Outcome {
        let Some(query) = &mut self.query else {
            return Outcome::Nothing;
        };
        let count = query.matches.len();
        match key.code {
            Code::Enter | Code::Tab | Code::Down | Code::Up if query.is_blank() => return Outcome::Nothing,
            Code::Enter => {
                return match query.matches.get(query.selected) {
                    Some(&index) => Outcome::Chosen(index, Click::from_modifiers(key.modifiers)),
                    None => Outcome::Nothing,
                };
            }
            Code::Tab | Code::Down | Code::Up if count > 0 => {
                let back = key.code == Code::Up || (key.code == Code::Tab && key.modifiers.shift);
                query.selected = (query.selected + if back { count - 1 } else { 1 }) % count;
            }
            Code::Backspace if query.text.is_empty() => self.query = None,
            Code::Backspace => {
                let mut text = std::mem::take(&mut query.text);
                text.pop();
                self.search(text);
            }
            _ => {
                let Some(typed) = key.text.filter(|c| !c.is_control()) else {
                    return Outcome::Nothing;
                };
                let mut text = std::mem::take(&mut query.text);
                text.push(typed);
                self.search(text);
            }
        }
        Outcome::Redraw
    }
}
