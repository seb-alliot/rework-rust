//! The cells of a sea: hexagons, named `q,r` as the bot stores them.
use std::str::FromStr;

/// In the order the bot goes through a sea: by `q`, then by `r`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Cell {
    pub(super) q: i32,
    pub(super) r: i32,
}

/// Where every sailor starts, in the middle of the sea.
pub(super) const START: Cell = Cell { q: 0, r: 0 };

/// Clockwise from the top left, as the buttons of the game.
const DIRECTIONS: [(i32, i32); 6] = [(0, -1), (1, -1), (1, 0), (0, 1), (-1, 1), (-1, 0)];

impl Cell {
    pub(super) fn neighbors(self) -> [Self; 6] {
        DIRECTIONS.map(|(q, r)| Self {
            q: self.q + q,
            r: self.r + r,
        })
    }

    pub(super) fn distance(self, other: Self) -> i32 {
        let (q, r) = (self.q - other.q, self.r - other.r);
        (q.abs() + r.abs() + (q + r).abs()) / 2
    }

    /// The cells at `radius` at most, this one included.
    pub(super) fn within(self, radius: i32) -> impl Iterator<Item = Self> {
        (-radius..=radius).flat_map(move |q| {
            let (first, last) = ((-radius).max(-q - radius), radius.min(radius - q));
            (first..=last).map(move |r| Self {
                q: self.q + q,
                r: self.r + r,
            })
        })
    }
}

impl FromStr for Cell {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (q, r) = text.split_once(',').ok_or(())?;
        let number = |text: &str| text.parse::<i32>().map_err(drop);
        Ok(Self {
            q: number(q)?,
            r: number(r)?,
        })
    }
}
