//! What the whole screen shows for each view: decides which pieces go where,
//! and `paint` draws them.

use crate::geometry::{Rect, Screen};
use crate::grid::Cell;
use crate::paint::{Bar, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, Palette, frame, label, rule};
use crate::raster::Canvas;
use crate::session::{Entry, GridView, View};
use crate::words::{self, Tongue};

enum Piece {
    Label {
        place: Rect,
        text: String,
        typed: usize,
    },
    /// Around an element: a match of the search, or the panel that scrolls.
    Frame {
        rect: Rect,
        chosen: bool,
    },
    /// A line of the grid.
    Rule(Rect),
    Bar {
        place: Rect,
        text: String,
        aside: String,
        cursor: bool,
    },
}

/// One monitor's share of a view.
pub struct Scene {
    pub screen: Screen,
    pieces: Vec<Piece>,
}

const BAR_MARGIN: i32 = 72;

impl Scene {
    /// Splits a view among the monitors that show some of it.
    pub fn of(view: &View<'_>, screens: &[Screen], tongue: Tongue) -> Vec<Scene> {
        let mut scenes: Vec<Scene> = screens
            .iter()
            .map(|&screen| Scene {
                screen,
                pieces: pieces(view, screen, screens, tongue),
            })
            .collect();
        scenes.retain(|scene| !scene.pieces.is_empty());
        // The line at the bottom goes where the action is.
        let elsewhere = |scene: &Scene| scene.pieces.iter().all(|p| matches!(p, Piece::Bar { .. }));
        if scenes.iter().any(|scene| !elsewhere(scene)) {
            scenes.retain(|scene| !elsewhere(scene));
        } else {
            scenes.truncate(1);
        }
        scenes
    }

    /// A message on its own.
    pub fn message(text: &str, screen: Screen) -> Scene {
        Scene {
            screen,
            pieces: vec![bar(screen, text.to_owned(), String::new(), false)],
        }
    }

    /// The part of the screen that has something on it.
    pub fn bounds(&self) -> Rect {
        let rects = self.pieces.iter().map(|piece| match piece {
            Piece::Label { place, .. } | Piece::Bar { place, .. } => *place,
            Piece::Frame { rect, .. } | Piece::Rule(rect) => *rect,
        });
        rects
            .reduce(|a, b| {
                Rect::new(
                    a.left.min(b.left),
                    a.top.min(b.top),
                    a.right.max(b.right),
                    a.bottom.max(b.bottom),
                )
            })
            .unwrap_or_default()
    }

    /// Draws everything on a canvas whose first pixel is `origin` on screen.
    pub fn draw(&self, canvas: &mut Canvas<'_>, origin: (i32, i32), palette: &Palette) {
        let scale = self.screen.scale;
        let shift = |r: &Rect| {
            Rect::new(
                r.left - origin.0,
                r.top - origin.1,
                r.right - origin.0,
                r.bottom - origin.1,
            )
        };
        for piece in &self.pieces {
            match piece {
                Piece::Label { place, text, typed } => {
                    label(canvas, shift(place), text, *typed, scale, palette)
                }
                Piece::Frame { rect, chosen } => frame(canvas, shift(rect), *chosen, scale, palette),
                Piece::Rule(rect) => rule(canvas, shift(rect), palette),
                Piece::Bar {
                    place,
                    text,
                    aside,
                    cursor,
                } => Bar {
                    text,
                    aside,
                    cursor: *cursor,
                }
                .draw(canvas, shift(place), scale, palette),
            }
        }
    }
}

/// What a label with so many letters takes.
fn label_room(letters: i32, scale: i32) -> (i32, i32) {
    let scaled = |pixels: i32| (pixels * scale + 50) / 100;
    (
        scaled(LABEL_PADDING) * 2 + scaled(LETTER_WIDTH) * letters,
        scaled(LABEL_HEIGHT),
    )
}

fn bar(screen: Screen, text: String, aside: String, cursor: bool) -> Piece {
    let (width, height) = Bar {
        text: &text,
        aside: &aside,
        cursor,
    }
    .size(screen.scale);
    let place = Rect::sized(
        screen.area.center().x - width / 2,
        screen.area.bottom - height - BAR_MARGIN * screen.scale / 100,
        width,
        height,
    );
    Piece::Bar {
        place: place.moved_inside(&screen.area),
        text,
        aside,
        cursor,
    }
}

/// The letters of a cell, laid out like the cells but as large as they need to
/// be, next to the area they divide.
fn pad(grid: &GridView<'_>, screen: Screen) -> Vec<Piece> {
    let (width, height) = label_room(1, screen.scale);
    let (area, first) = (grid.area, grid.cells[0].rect);
    let across = |cell: &Rect| grid.cells.iter().filter(|c| c.rect.top == cell.top).count() as i32;
    let columns = across(&first);
    let rows = grid.cells.len() as i32 / columns;
    let gap = height / 4;
    let size = |count: i32, each: i32| count * (each + gap) - gap;
    let (wide, high) = (size(columns, width), size(rows, height));
    let right = area.right + gap * 2;
    let left = if right + wide <= screen.area.right {
        right
    } else {
        area.left - gap * 2 - wide
    };
    let place = Rect::sized(left, area.center().y - high / 2, wide, high).moved_inside(&screen.area);
    let keys = grid.cells.iter().zip(0..).map(|(cell, i)| Piece::Label {
        place: Rect::sized(
            place.left + i % columns * (width + gap),
            place.top + i / columns * (height + gap),
            width,
            height,
        ),
        text: cell.label.clone(),
        typed: 0,
    });
    keys.collect()
}

fn pieces(view: &View<'_>, screen: Screen, screens: &[Screen], tongue: Tongue) -> Vec<Piece> {
    // The monitor with most of it: something may stick out of all of them.
    let shared = |screen: &Screen, rect: &Rect| screen.area.intersect(rect).area();
    let here = |rect: &Rect| {
        let most = screens
            .iter()
            .max_by_key(|s| (shared(s, rect), std::cmp::Reverse(s.area.left)));
        most.is_some_and(|most| most.area == screen.area)
    };
    let grown = |rect: &Rect| {
        let by = (2 * screen.scale / 100).max(1);
        let rect = Rect::new(rect.left - by, rect.top - by, rect.right + by, rect.bottom + by);
        rect.intersect(&screen.area)
    };
    match view {
        View::Nothing => Vec::new(),
        View::Labels {
            entries,
            typed,
            keep_going,
        } => {
            let shown = |e: &&Entry| here(&e.place) && e.label.starts_with(typed);
            let labels = entries.iter().filter(shown).map(|e| Piece::Label {
                place: e.place,
                text: e.label.clone(),
                typed: typed.len(),
            });
            let mut pieces: Vec<Piece> = labels.collect();
            if *keep_going {
                pieces.push(bar(
                    screen,
                    words::keep_going(tongue).into(),
                    String::new(),
                    false,
                ));
            }
            pieces
        }
        View::Search { entries, query } => {
            let mut pieces = Vec::new();
            // The chosen one last, on top. Until there is a word, no frames:
            // everything matches.
            for (order, &index) in query.matches.iter().enumerate().rev() {
                let rect = &entries[index].target.rect;
                if here(rect) && !query.is_blank() {
                    pieces.push(Piece::Frame {
                        rect: grown(rect),
                        chosen: order == query.selected,
                    });
                }
            }
            let (text, aside) = if query.is_blank() {
                (String::new(), words::search_hint(tongue).to_owned())
            } else {
                (query.text.clone(), query.matches.len().to_string())
            };
            pieces.push(bar(screen, text, aside, true));
            pieces
        }
        View::Grid(grid) if here(&grid.area) => {
            let mut pieces = Vec::new();
            for cell in grid.cells {
                pieces.push(Piece::Rule(cell.rect));
            }
            let (width, height) = label_room(grid.cells[0].label.len() as i32, screen.scale);
            let fits = |cell: &Cell| cell.rect.width() >= width && cell.rect.height() >= height;
            // Two letters are only on the first screen, whose cells make room.
            if grid.cells[0].label.len() == 1 && !grid.cells.iter().all(fits) {
                pieces.extend(pad(grid, screen));
                return pieces;
            }
            for cell in grid.cells.iter().filter(|c| c.label.starts_with(grid.typed)) {
                let c = cell.rect.center();
                let place = Rect::sized(c.x - width / 2, c.y - height / 2, width, height);
                pieces.push(Piece::Label {
                    place: place.moved_inside(&screen.area),
                    text: cell.label.clone(),
                    typed: grid.typed.len(),
                });
            }
            pieces
        }
        View::Grid(_) => Vec::new(),
        View::Scroll { area } if here(area) => vec![
            Piece::Frame {
                rect: area.intersect(&screen.area),
                chosen: true,
            },
            bar(screen, words::scroll_hint(tongue).into(), String::new(), false),
        ],
        View::Scroll { .. } => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::{ForeignText, Target, TargetId};

    const SCREENS: [Screen; 2] = [
        Screen {
            area: Rect::new(0, 0, 1920, 1080),
            scale: 100,
        },
        Screen {
            area: Rect::new(1920, 0, 5760, 2160),
            scale: 200,
        },
    ];

    fn entry(label: &str, x: i32) -> Entry {
        Entry {
            target: Target {
                id: TargetId(x as u32),
                rect: Rect::sized(x, 100, 80, 30),
                name: ForeignText::new("x"),
            },
            label: label.into(),
            place: Rect::sized(x, 130, 26, 20),
        }
    }

    fn labels(entries: &[Entry], typed: &str, keep_going: bool) -> Vec<Scene> {
        let view = View::Labels {
            entries,
            typed,
            keep_going,
        };
        Scene::of(&view, &SCREENS, Tongue::English)
    }

    #[test]
    fn labels_that_do_not_match_go_away() {
        let entries = [entry("ms", 100), entry("ma", 200), entry("ps", 300)];
        assert_eq!(labels(&entries, "", false)[0].pieces.len(), 3);
        assert_eq!(labels(&entries, "m", false)[0].pieces.len(), 2);
    }

    #[test]
    fn each_monitor_draws_its_own_labels() {
        let entries = [entry("ms", 100), entry("ma", 3000)];
        let scenes = labels(&entries, "", false);
        assert_eq!(scenes.len(), 2);
        for scene in &scenes {
            assert!(scene.screen.area.encloses(&scene.bounds()));
        }
    }

    #[test]
    fn the_hint_goes_only_where_the_labels_are() {
        let scenes = labels(&[entry("s", 3000)], "", true);
        assert_eq!(scenes.len(), 1);
        assert_eq!(scenes[0].screen, SCREENS[1]);
    }

    #[test]
    fn every_step_of_the_grid_says_what_to_type() {
        let sizes = [(1366, 768), (1920, 1080), (1280, 720), (3840, 2160)];
        let alphabets = [
            crate::labels::DEFAULT_ALPHABET,
            "abcdefghijklmnopqrstuvwxyz",
            "sad",
        ];
        for ((width, height), alphabet) in sizes.into_iter().flat_map(|s| alphabets.map(|a| (s, a))) {
            for scale in [80, 100, 125, 150, 200, 300, 600] {
                let area = Rect::new(0, 0, width, height);
                let screen = Screen { area, scale };
                let mut grid = crate::grid::Grid::new(area, alphabet, label_room(2, scale));
                loop {
                    let cells = grid.cells().to_vec();
                    let view = View::Grid(crate::session::GridView {
                        area: grid.area(),
                        cells: &cells,
                        typed: "",
                    });
                    let scenes = Scene::of(&view, &[screen], Tongue::English);
                    let places = scenes[0].pieces.iter().filter_map(|p| match p {
                        Piece::Label { place, .. } => Some(*place),
                        _ => None,
                    });
                    let places: Vec<Rect> = places.collect();
                    assert_eq!(places.len(), cells.len(), "{width}x{height} {alphabet} {scale} %");
                    for (i, place) in places.iter().enumerate() {
                        assert!(area.encloses(place), "{place:?} off screen, {scale} %");
                        let apart = |other: &Rect| place.intersect(other).area() == 0;
                        assert!(
                            places[..i].iter().all(apart),
                            "{width}x{height} {alphabet} {scale} %"
                        );
                    }
                    if grid.choose(&cells[cells.len() / 2].label).is_some() {
                        break;
                    }
                }
            }
        }
    }

    #[test]
    fn everything_drawn_stays_inside_the_bounds() {
        let entries = [entry("ms", 100), entry("ma", 200)];
        let scene = &labels(&entries, "m", true)[0];
        let bounds = scene.bounds();
        let (width, height) = (bounds.width() + 20, bounds.height() + 20);
        let mut pixels = vec![0; (width * height) as usize];
        let mut canvas = Canvas {
            width,
            height,
            pixels: &mut pixels,
        };
        scene.draw(
            &mut canvas,
            (bounds.left - 10, bounds.top - 10),
            &crate::paint::DARK,
        );
        let edge = |i: i32| {
            let (x, y) = (i % width, i / width);
            x < 10 || y < 10 || x >= width - 10 || y >= height - 10
        };
        assert!((0..width * height).all(|i| !edge(i) || pixels[i as usize] == 0));
    }
}
