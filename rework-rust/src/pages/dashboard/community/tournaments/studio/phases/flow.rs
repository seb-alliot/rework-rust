//! Where the players of each phase go.
use super::limits::{LARGEST_SLICE, USUAL_SLICE};
use crate::answer::{Node, Phase, Places, Route, Source};

pub struct Flow {
    pub entrants: Node,
    pub phases: Vec<Node>,
}

impl Flow {
    pub fn of(phases: &[Phase], entrants: i64) -> Self {
        let mut flow = Self {
            entrants: Node {
                plays: entrants.max(0),
                ..Node::default()
            },
            phases: Vec::with_capacity(phases.len()),
        };
        for (to, phase) in phases.iter().enumerate() {
            let Source { first, last, .. } = phase.source;
            let from = match phase.source.phase {
                Some(from) => &mut flow.phases[from],
                None => &mut flow.entrants,
            };
            let last = last.min(from.plays);
            let plays = (last - first + 1).max(0);
            let base = from.base + first - 1;
            if plays > 0 {
                from.routes.push(Route {
                    to,
                    places: Places { first, last },
                });
            }
            flow.phases.push(Node {
                plays,
                base,
                ..Node::default()
            });
        }
        for node in std::iter::once(&mut flow.entrants).chain(&mut flow.phases) {
            node.stops = node.places_left();
        }
        flow
    }

    /// The phases that take places already gone elsewhere: their players would
    /// play two phases at once.
    pub fn overlaps(&self) -> Vec<usize> {
        let mut faulty = Vec::new();
        for node in std::iter::once(&self.entrants).chain(&self.phases) {
            for (at, route) in node.routes.iter().enumerate() {
                let meets = node.routes[..at].iter().any(|other| {
                    other.places.first <= route.places.last
                        && route.places.first <= other.places.last
                });
                if meets {
                    faulty.push(route.to);
                }
            }
        }
        faulty.sort_unstable();
        faulty
    }
}

/// Which players a new phase may take.
#[derive(Clone, Copy)]
pub enum Slice {
    Top,
    Next,
    All,
}

impl Node {
    /// The final places no route takes.
    fn places_left(&self) -> Vec<Places> {
        let mut routes: Vec<_> = self.routes.iter().map(|route| route.places).collect();
        routes.sort_by_key(|places| places.first);
        let mut left = Vec::new();
        let mut next = 1;
        for route in routes {
            if route.first > next {
                left.push((next, route.first - 1));
            }
            next = next.max(route.last + 1);
        }
        if next <= self.plays {
            left.push((next, self.plays));
        }
        left.into_iter()
            .map(|(first, last)| Places {
                first: self.base + first,
                last: self.base + last,
            })
            .collect()
    }

    /// Right after the slices already gone.
    fn next_slice(&self) -> Places {
        let furthest = self
            .routes
            .iter()
            .map(|route| route.places)
            .max_by_key(|places| places.last);
        match furthest {
            None => Places {
                first: 1,
                last: USUAL_SLICE,
            },
            Some(places) => {
                let size = (places.last - places.first + 1).min(LARGEST_SLICE);
                Places {
                    first: places.last + 1,
                    last: places.last + size.max(2),
                }
            }
        }
    }

    /// What a new phase may take from it: two players at least, each slice once.
    pub fn slices(&self) -> Vec<(Slice, Places)> {
        let places = |first, last| Places { first, last };
        let mut slices = Vec::new();
        if self.plays >= 4 {
            let half = (self.plays / 2).min(LARGEST_SLICE);
            slices.push((Slice::Top, places(1, half)));
        }
        if !self.routes.is_empty() {
            let next = self.next_slice();
            slices.push((Slice::Next, places(next.first, next.last.min(self.plays))));
        }
        slices.push((Slice::All, places(1, self.plays)));
        let mut kept: Vec<(Slice, Places)> = Vec::new();
        for (slice, places) in slices {
            if places.last > places.first && kept.iter().all(|(_, other)| *other != places) {
                kept.push((slice, places));
            }
        }
        kept
    }
}

#[derive(Clone, Copy, Default)]
pub struct Cell {
    pub column: i64,
    pub row: i64,
}

/// A column by depth, the entrants on the left; in each, the phases in the order
/// of those that feed them, so that few links cross.
pub struct Schema {
    pub entrants: Cell,
    pub phases: Vec<Cell>,
    pub columns: i64,
    pub rows: i64,
}

impl Schema {
    pub fn of(phases: &[Phase]) -> Self {
        let mut schema = Self {
            entrants: Cell::default(),
            phases: Vec::with_capacity(phases.len()),
            columns: 1,
            rows: 1,
        };
        for phase in phases {
            let column = schema.before(phase).column + 1;
            schema.phases.push(Cell { column, row: 0 });
            schema.columns = schema.columns.max(column + 1);
        }
        for column in 1..schema.columns {
            let mut members: Vec<_> = (0..phases.len())
                .filter(|index| schema.phases[*index].column == column)
                .collect();
            members.sort_by_key(|index| {
                let phase = &phases[*index];
                (schema.before(phase).row, phase.source.first, *index)
            });
            schema.rows = schema.rows.max(members.len() as i64);
            for (row, index) in members.into_iter().enumerate() {
                schema.phases[index].row = row as i64;
            }
        }
        schema
    }

    /// Where the players of `phase` come from.
    pub fn before(&self, phase: &Phase) -> Cell {
        phase
            .source
            .phase
            .map_or(self.entrants, |from| self.phases[from])
    }
}
