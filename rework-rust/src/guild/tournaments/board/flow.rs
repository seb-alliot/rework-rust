//! How many play each phase, which places leave for which phase, and which
//! stop there. It follows from the settings and the number of entrants.
use runique::prelude::Serialize;

use super::phases::Phase;

/// Places of a ranking, both ends included.
#[derive(Clone, Copy, Serialize)]
pub struct Places {
    pub first: i64,
    pub last: i64,
}

#[derive(Clone, Copy, Serialize)]
pub struct Route {
    pub to: usize,
    #[serde(flatten)]
    pub places: Places,
}

impl Places {
    pub fn hold(&self, place: i64) -> bool {
        (self.first..=self.last).contains(&place)
    }
}

/// What becomes of the players of a phase, or of the entrants.
#[derive(Clone, Default, Serialize)]
pub struct Node {
    pub plays: i64,
    /// The final places already taken before the phase.
    pub base: i64,
    pub routes: Vec<Route>,
    /// The final places of those who stop there.
    pub stops: Vec<Places>,
}

impl Node {
    /// The routes from the best places on.
    pub fn sorted_routes(&self) -> Vec<Route> {
        let mut routes = self.routes.clone();
        routes.sort_by_key(|route| route.places.first);
        routes
    }

    /// The places no route takes, among all those of the tournament.
    fn left(&self) -> Vec<Places> {
        let mut left = Vec::new();
        let mut keep = |first: i64, last: i64| {
            left.push(Places {
                first: self.base + first,
                last: self.base + last,
            });
        };
        let mut next = 1;
        for Route { places, .. } in self.sorted_routes() {
            if places.first > next {
                keep(next, places.first - 1);
            }
            next = Ord::max(next, places.last + 1);
        }
        if next <= self.plays {
            keep(next, self.plays);
        }
        left
    }
}

pub struct Flow {
    pub entrants: Node,
    pub phases: Vec<Node>,
}

impl Flow {
    pub fn of(phases: &[Phase], entrants: usize) -> Self {
        let mut flow = Self {
            entrants: Node {
                plays: entrants as i64,
                ..Node::default()
            },
            phases: Vec::new(),
        };
        for (to, phase) in phases.iter().enumerate() {
            let first = phase.source.first;
            // A phase only comes from one above it.
            let from = match phase.source.phase {
                Some(from) => &mut flow.phases[from],
                None => &mut flow.entrants,
            };
            let last = Ord::min(phase.source.last, from.plays);
            let plays = Ord::max(0, last - first + 1);
            if plays > 0 {
                from.routes.push(Route {
                    to,
                    places: Places { first, last },
                });
            }
            let base = from.base + first - 1;
            flow.phases.push(Node {
                plays,
                base,
                ..Node::default()
            });
        }
        flow.entrants.stops = flow.entrants.left();
        for node in &mut flow.phases {
            node.stops = node.left();
        }
        flow
    }
}
