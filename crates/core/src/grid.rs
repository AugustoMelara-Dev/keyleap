//! Splits the screen until a point is reached. Works where no app says what is
//! on screen: games, canvases, old programs.

use crate::geometry::{Point, Rect};

/// Cells this small are a point.
const SMALLEST: i32 = 14;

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
    /// The letters of each of them.
    chosen: String,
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
            chosen: String::new(),
            cells: Vec::new(),
        };
        grid.split();
        grid
    }

    pub fn area(&self) -> Rect {
        self.path[self.path.len() - 1]
    }

    /// The first part chosen, or the whole screen.
    pub fn block(&self) -> Rect {
        self.path[1.min(self.path.len() - 1)]
    }

    pub fn letters(&self) -> &str {
        &self.chosen
    }

    pub fn point(&self) -> Point {
        self.area().center()
    }

    /// The middle of the cells that these letters leave.
    pub fn point_of(&self, typed: &str) -> Point {
        let left = self.cells.iter().filter(|cell| cell.label.starts_with(typed));
        let around = left.map(|cell| cell.rect).reduce(|a, b| {
            Rect::new(
                a.left.min(b.left),
                a.top.min(b.top),
                a.right.max(b.right),
                a.bottom.max(b.bottom),
            )
        });
        around.unwrap_or(self.area()).center()
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Whether choosing one of these clicks, instead of splitting it. All of
    /// them do or none does, even if one is a pixel larger than the next.
    pub fn is_the_last_step(cells: &[Cell]) -> bool {
        let small = |c: &Cell| c.rect.width() <= SMALLEST && c.rect.height() <= SMALLEST;
        cells.iter().any(small)
    }

    /// Enters a cell. Returns the point once there is nothing left to split.
    pub fn choose(&mut self, label: &str) -> Option<Point> {
        let cell = self.cells.iter().find(|cell| cell.label == label)?.rect;
        self.path.push(cell);
        self.chosen.push_str(label);
        if Self::is_the_last_step(&self.cells) {
            self.cells.clear();
        } else {
            self.split();
        }
        self.cells.is_empty().then(|| self.point())
    }

    /// Back to the previous area. False when it is already the whole screen.
    pub fn back(&mut self) -> bool {
        if self.path.len() == 1 {
            return false;
        }
        self.path.pop();
        // Two letters for the first one, one for each of the rest.
        let left = if self.path.len() == 1 { 0 } else { self.path.len() };
        self.chosen.truncate(left);
        self.split();
        true
    }

    fn split(&mut self) {
        let (area, screen) = (self.area(), self.path[0]);
        let first = self.path.len() == 1;
        let letters: Vec<char> = self.alphabet.chars().collect();
        let count = letters.len() as i32;
        // The letters have one arrangement and keep it from step to step.
        let (columns, rows) = match count {
            12.. => (4, 3),
            9..12 => (3, 3),
            6..9 => (3, 2),
            _ => (3, 1),
        };
        // With few letters, one way only: the longest side first.
        let shape = if count >= 9 { screen } else { area };
        let (columns, rows) = if shape.width() >= shape.height() {
            (columns, rows)
        } else {
            (rows, columns)
        };
        let one = |i: i32| letters[i as usize].to_string();
        self.cells = if !first {
            let columns = columns.min(area.width() / 4).max(1);
            let rows = rows.min(area.height() / 4).max(1);
            cells_of(area, columns, rows, |x, y| Some(one(y * columns + x)))
        } else if count >= 9
            && area.width() / (columns * columns) >= self.room.0
            && area.height() / (rows * rows) >= self.room.1
        {
            // The first letter says which block, the second which of its cells.
            cells_of(area, columns * columns, rows * rows, |x, y| {
                let block = one(y / rows * columns + x / columns);
                Some(block + &one(y % rows * columns + x % columns))
            })
        } else {
            // As many as there are pairs, close to squares.
            let pairs = count * count;
            let columns = f64::from(pairs) * f64::from(area.width()) / f64::from(area.height().max(1));
            let columns = (columns.sqrt() as i32).clamp(1, pairs);
            let rows = (pairs / columns).min(area.height() / self.room.1).max(1);
            let columns = columns.min(area.width() / self.room.0).max(1);
            cells_of(area, columns, rows, |x, y| {
                let i = y * columns + x;
                (i < pairs).then(|| one(i / count) + &one(i % count))
            })
        };
    }
}

/// Row by row, without holes between one and the next.
fn cells_of(area: Rect, columns: i32, rows: i32, label: impl Fn(i32, i32) -> Option<String>) -> Vec<Cell> {
    let edge = |start: i32, size: i32, i: i32, n: i32| {
        start + (i64::from(size) * i64::from(i) / i64::from(n)) as i32
    };
    let places = (0..rows).flat_map(|y| (0..columns).map(move |x| (x, y)));
    let cell = |(x, y)| {
        let rect = Rect::new(
            edge(area.left, area.width(), x, columns),
            edge(area.top, area.height(), y, rows),
            edge(area.left, area.width(), x + 1, columns),
            edge(area.top, area.height(), y + 1, rows),
        );
        label(x, y).map(|label| Cell { rect, label })
    };
    places.filter_map(cell).collect()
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
    fn the_same_letter_is_always_in_the_same_place() {
        let mut grid = Grid::new(Rect::new(0, 0, 1920, 1080), DEFAULT_ALPHABET, (28, 20));
        let of_block = |grid: &Grid| -> Vec<Rect> {
            let block = grid.cells().iter().filter(|cell| cell.label.starts_with('a'));
            block.map(|cell| cell.rect).collect()
        };
        // "a" is the second of the four blocks on top.
        assert!(
            of_block(&grid)
                .iter()
                .all(|r| (480..960).contains(&r.left) && r.bottom <= 360)
        );
        while grid.choose(&grid.cells()[0].label.clone()).is_none() {
            let second = &grid.cells()[1];
            assert_eq!(second.label, "a");
            assert_eq!((second.rect.top, grid.cells().len()), (grid.area().top, 12));
        }
    }

    #[test]
    fn going_back_restores_the_same_cells() {
        let mut grid = Grid::new(Rect::new(0, 0, 1920, 1080), DEFAULT_ALPHABET, (28, 20));
        let first = grid.cells().to_vec();
        grid.choose(&first[40].label);
        assert!(grid.back());
        assert_eq!((grid.cells(), grid.letters()), (&first[..], ""));
        assert!(!grid.back());
        grid.choose(&first[40].label);
        let inside = grid.clone();
        let label = grid.cells()[2].label.clone();
        grid.choose(&label);
        assert_eq!(grid.letters(), first[40].label.clone() + &label);
        assert_eq!(grid.block(), first[40].rect);
        assert!(grid.back());
        assert_eq!((grid.cells(), grid.letters()), (inside.cells(), inside.letters()));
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
