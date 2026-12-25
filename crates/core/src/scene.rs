//! What the whole screen shows for each view: decides which pieces go where,
//! and `paint` draws them.

use crate::geometry::{Rect, Screen};
use crate::grid::{Cell, Grid};
use crate::lens::{Lens, Picture, SHADE};
use crate::paint::{Bar, LABEL_HEIGHT, LABEL_PADDING, LETTER_WIDTH, Palette, frame, key, rule};
use crate::raster::Canvas;
use crate::session::{Entry, GridView, View};
use crate::words::{self, Tongue};

enum Piece {
    Label {
        place: Rect,
        text: String,
        typed: usize,
        clicks: bool,
    },
    /// Around an element: a match of the search, or the panel that scrolls.
    Frame {
        rect: Rect,
        chosen: bool,
    },
    /// Over the whole screen, behind what matters now.
    Shade(Rect),
    /// The lines around a cell of the grid.
    Rule(Rect),
    Lens(Lens),
    Bar {
        place: Rect,
        bar: Bar,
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
            pieces: vec![bar(screen, notice(text))],
        }
    }

    /// The part of the screen that has something on it.
    pub fn bounds(&self) -> Rect {
        let rects = self.pieces.iter().map(|piece| match piece {
            Piece::Label { place, .. } | Piece::Bar { place, .. } => *place,
            Piece::Frame { rect, .. } | Piece::Rule(rect) | Piece::Shade(rect) => *rect,
            Piece::Lens(lens) => lens.place,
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
    /// `under` is what a lens enlarges; without it, it has only letters.
    pub fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        origin: (i32, i32),
        palette: &Palette,
        under: Option<Picture<'_>>,
    ) {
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
                Piece::Label {
                    place,
                    text,
                    typed,
                    clicks,
                } => key(canvas, shift(place), text, *typed, *clicks, scale, palette),
                Piece::Lens(lens) => lens.draw(canvas, origin, palette, scale, under),
                Piece::Frame { rect, chosen } => frame(canvas, shift(rect), *chosen, scale, palette),
                Piece::Shade(rect) => canvas.shade(shift(rect), SHADE),
                Piece::Rule(rect) => rule(canvas, shift(rect), 45, palette),
                Piece::Bar { place, bar } => bar.draw(canvas, shift(place), scale, palette),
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

/// Only words.
fn notice(text: &str) -> Bar {
    Bar {
        text: text.to_owned(),
        ..Default::default()
    }
}

fn bar(screen: Screen, bar: Bar) -> Piece {
    let (width, height) = bar.size(screen.scale);
    let place = Rect::sized(
        screen.area.center().x - width / 2,
        screen.area.bottom - height - BAR_MARGIN * screen.scale / 100,
        width,
        height,
    );
    Piece::Bar {
        place: place.moved_inside(&screen.area),
        bar,
    }
}

/// The lines and letters that divide the whole screen, or a lens over the part
/// already chosen.
fn grid_pieces(grid: &GridView<'_>, screen: Screen) -> Vec<Piece> {
    let letters = grid.cells[0].label.len();
    let size = label_room(letters as i32, screen.scale);
    let clicks = Grid::is_the_last_step(grid.cells);
    let key = |place: Rect, cell: &Cell| Piece::Label {
        place: place.moved_inside(&screen.area),
        text: cell.label.clone(),
        typed: grid.typed.len(),
        clicks,
    };
    if letters == 1 {
        let cells: Vec<Rect> = grid.cells.iter().map(|cell| cell.rect).collect();
        let lens = Lens::new(grid.block, grid.area, &cells, size, clicks, screen);
        let places: Vec<Rect> = lens.keys(size).collect();
        let keys = places
            .into_iter()
            .zip(grid.cells)
            .map(|(place, cell)| key(place, cell));
        let keys: Vec<Piece> = keys.collect();
        // Which part of the screen this is: above it, or below at the top.
        let (wide, high) = label_room(grid.path.len() as i32, screen.scale);
        let gap = 4 * screen.scale / 100;
        let above = lens.place.top - gap - high;
        let top = if above < screen.area.top {
            lens.place.bottom + gap
        } else {
            above
        };
        let path = Piece::Label {
            place: Rect::sized(lens.place.left, top, wide, high),
            text: grid.path.to_owned(),
            typed: grid.path.len(),
            clicks: false,
        };
        let mut pieces = vec![Piece::Shade(screen.area), Piece::Lens(lens)];
        // On a small screen it may take all there is.
        if top + high <= screen.area.bottom {
            pieces.push(path);
        }
        pieces.extend(keys);
        return pieces;
    }
    let mut pieces = Vec::new();
    let left = |cell: &&Cell| cell.label.starts_with(grid.typed);
    for cell in grid.cells.iter().filter(left) {
        pieces.push(Piece::Rule(cell.rect));
    }
    for cell in grid.cells.iter().filter(left) {
        // In the corner: the middle is what the cell is about.
        let room = (cell.rect.width() - size.0).min(cell.rect.height() - size.1);
        let by = (3 * screen.scale / 100).min(room / 2).max(0);
        let place = Rect::sized(cell.rect.left + by, cell.rect.top + by, size.0, size.1);
        pieces.push(key(place, cell));
    }
    pieces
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
    // The marks of one match stay clear of the marks of the next.
    let grown = |rect: &Rect, chosen: bool| {
        let by = (if chosen { 4 } else { 1 } * screen.scale / 100).max(1);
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
                clicks: e.label.len() == typed.len() + 1,
            });
            let mut pieces: Vec<Piece> = labels.collect();
            if *keep_going {
                // Under them: the letters matter more than the hint.
                pieces.insert(0, bar(screen, notice(words::keep_going(tongue))));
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
                    let chosen = order == query.selected;
                    pieces.push(Piece::Frame {
                        rect: grown(rect, chosen),
                        chosen,
                    });
                }
            }
            let line = if query.is_blank() {
                Bar {
                    aside: words::search_hint(tongue).to_owned(),
                    cursor: true,
                    ..Default::default()
                }
            } else {
                let count = query.matches.len();
                let (aside, key) = match count {
                    0 => (words::no_match(tongue).to_owned(), ""),
                    _ => (format!("{} / {count}", query.selected + 1), "Enter"),
                };
                Bar {
                    text: query.text.clone(),
                    aside,
                    key,
                    cursor: true,
                }
            };
            pieces.push(bar(screen, line));
            pieces
        }
        View::Grid(grid) if here(&grid.area) => grid_pieces(grid, screen),
        View::Grid(_) => Vec::new(),
        View::Scroll { area } if here(area) => vec![
            Piece::Frame {
                rect: area.intersect(&screen.area),
                chosen: true,
            },
            bar(screen, notice(words::scroll_hint(tongue))),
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

    /// In front of a label at the bottom, nobody could read its letters.
    #[test]
    fn the_hint_of_several_clicks_goes_under_the_labels() {
        let entries = [entry("s", 100), entry("a", 200)];
        let scene = &labels(&entries, "", true)[0];
        assert_eq!(scene.pieces.len(), 3);
        assert!(matches!(scene.pieces[0], Piece::Bar { .. }));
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
                        block: grid.block(),
                        path: grid.letters(),
                        cells: &cells,
                        typed: "",
                    });
                    let scenes = Scene::of(&view, &[screen], Tongue::English);
                    let places = scenes[0].pieces.iter().filter_map(|p| match p {
                        Piece::Label { place, typed: 0, .. } => Some(*place),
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
            None,
        );
        let edge = |i: i32| {
            let (x, y) = (i % width, i / width);
            x < 10 || y < 10 || x >= width - 10 || y >= height - 10
        };
        assert!((0..width * height).all(|i| !edge(i) || pixels[i as usize] == 0));
    }
}
