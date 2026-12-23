//! Splits the screen until a point is reached. Works where no app says what is
//! on screen: games, canvases, old programs.

use crate::geometry::{Point, Rect};

/// Cells this small are a point.
const SMALLEST: i32 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub rect: Rect,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct Grid {
    alphabet: String,
    /// What the label of a cell takes on the first screen.
    room: (i32, i32),
    /// The areas chosen so far, whole screen first.
    path: Vec<Rect>,
    cells: Vec<Cell>,
}

impl Grid {
    /// `alphabet` must be one that `Labeler::new` accepts. The first cells are
    /// not smaller than `room`; the letters of later ones can go elsewhere.
    pub fn new(screen: Rect, alphabet: &str, room: (i32, i32)) -> Self {
        let mut grid = Grid {
            alphabet: alphabet.to_owned(),
            room: (room.0.max(4), room.1.max(4)),
            path: vec![screen],
            cells: Vec::new(),
        };
        grid.split();
        grid
    }

    pub fn area(&self) -> Rect {
        self.path[self.path.len() - 1]
    }

    pub fn point(&self) -> Point {
        self.area().center()
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Enters a cell. Returns the point once there is nothing left to split.
    pub fn choose(&mut self, label: &str) -> Option<Point> {
        let cell = self.cells.iter().find(|cell| cell.label == label)?.rect;
        self.path.push(cell);
        self.split();
        self.cells.is_empty().then(|| self.point())
    }

    /// Back to the previous area. False when it is already the whole screen.
    pub fn back(&mut self) -> bool {
        if self.path.len() == 1 {
            return false;
        }
        self.path.pop();
        self.split();
        true
    }

    fn split(&mut self) {
        let area = self.area();
        let letters = self.alphabet.len() as i32;
        let first = self.path.len() == 1;
        let (long, short) = match letters {
            12.. => (4, 3),
            9..12 => (3, 3),
            6..9 => (3, 2),
            _ => (3, 1),
        };
        let (columns, rows) = if first {
            // Two letters per cell on the first screen, close to square cells.
            let cells = (letters * letters) as f64;
            let columns = (cells * f64::from(area.width()) / f64::from(area.height().max(1))).sqrt();
            let columns = (columns as i32).clamp(1, letters * letters);
            (columns, letters * letters / columns)
        } else if area.width() <= SMALLEST && area.height() <= SMALLEST {
            (0, 0)
        } else if area.width() >= area.height() {
            (long, short)
        } else {
            (short, long)
        };
        let (width, height) = if first { self.room } else { (4, 4) };
        let columns = columns.min((area.width() / width).max(1));
        let rows = rows.min((area.height() / height).max(1));
        // Every cell of a screen gets a label of the same length, and cells
        // that share the first letter are neighbours.
        let letters: Vec<char> = self.alphabet.chars().collect();
        let labels: Vec<String> = if first {
            letters
                .iter()
                .flat_map(|a| letters.iter().map(move |b| format!("{a}{b}")))
                .collect()
        } else {
            letters.iter().map(char::to_string).collect()
        };
        let labels = labels.into_iter().take((columns * rows).max(0) as usize);
        let edge = |start: i32, size: i32, i: i32, n: i32| {
            start + (i64::from(size) * i64::from(i) / i64::from(n)) as i32
        };
        self.cells = labels
            .enumerate()
            .map(|(i, label)| {
                let (column, row) = (i as i32 % columns, i as i32 / columns);
                let rect = Rect::new(
                    edge(area.left, area.width(), column, columns),
                    edge(area.top, area.height(), row, rows),
                    edge(area.left, area.width(), column + 1, columns),
                    edge(area.top, area.height(), row + 1, rows),
                );
                Cell { rect, label }
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::DEFAULT_ALPHABET;
    use proptest::prelude::*;

    #[test]
    fn a_full_hd_screen_takes_four_letters() {
        let mut grid = Grid::new(Rect::new(0, 0, 1920, 1080), DEFAULT_ALPHABET, (28, 20));
        assert!(grid.cells().iter().all(|cell| cell.label.len() == 2));
        let mut typed = 0;
        loop {
            let label = grid.cells()[3].label.clone();
            typed += label.len();
            if grid.choose(&label).is_some() {
                break;
            }
        }
        assert!(typed <= 5, "{typed} letters");
    }

    #[test]
    fn going_back_restores_the_same_cells() {
        let mut grid = Grid::new(Rect::new(0, 0, 1920, 1080), DEFAULT_ALPHABET, (28, 20));
        let first = grid.cells().to_vec();
        grid.choose(&first[40].label);
        assert!(grid.back());
        assert_eq!(grid.cells(), first);
        assert!(!grid.back());
    }

    proptest! {
        /// Every pixel can be reached, and the final click is close to it.
        #[test]
        fn any_pixel_can_be_reached(
            x in 0i32..3840, y in 0i32..2160,
            left in -3840i32..100, width in 640i32..3840, height in 480i32..2160,
            size in 3usize..=26, room in (4i32..160, 4i32..120),
        ) {
            let alphabet: String = ('a'..='z').take(size).collect();
            let wanted = Point { x: left + x % width, y: y % height };
            let mut grid = Grid::new(Rect::sized(left, 0, width, height), &alphabet, room);
            for _ in 0..20 {
                let cell = grid.cells().iter().find(|cell| cell.rect.contains(wanted));
                let label = cell.expect("a hole in the grid").label.clone();
                if let Some(point) = grid.choose(&label) {
                    prop_assert!((point.x - wanted.x).abs() <= SMALLEST && (point.y - wanted.y).abs() <= SMALLEST);
                    return Ok(());
                }
            }
            prop_assert!(false, "never ended");
        }
    }
}
