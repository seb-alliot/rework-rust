//! The phases as the bot will read them, the formats ready to use, and where the
//! players of each phase go. These follow `packages/shared/src/tournaments`,
//! which still has the last word: the bot reads again whatever is saved.
use runique::prelude::*;

use super::super::answer::{Node, Phase, PhaseKind, Places, Route, Source};

pub const BEST_OF: [i64; 4] = [1, 3, 5, 7];
pub const MOST_PHASES: usize = 8;
pub const MOST_ENTRANTS: i64 = 256;
pub const LONGEST_PHASE_NAME: usize = 60;
/// Beyond, the preview can't be read at a glance.
pub const MOST_SAMPLES: i64 = 64;
/// A vote has a button for each player of the lobby.
pub const MOST_VOTE_CHOICES: i64 = 20;
const USUAL_POINTS: [i64; 7] = [10, 7, 5, 4, 3, 2, 1];
const MOST_POINT_PLACES: usize = 100;
const MOST_POINTS: i64 = 10_000;
/// The most players of a new slice.
const LARGEST_SLICE: i64 = 8;
const USUAL_SLICE: i64 = 4;

impl Default for Source {
    fn default() -> Self {
        Self {
            phase: None,
            first: 1,
            last: MOST_ENTRANTS,
        }
    }
}

impl Default for Phase {
    fn default() -> Self {
        Self {
            kind: PhaseKind::Single,
            name: String::new(),
            best_of: 1,
            final_best_of: None,
            source: Source::default(),
            third_place: false,
            grand_final_reset: false,
            group_count: 2,
            legs: 1,
            rounds: 0,
            lobby_size: 16,
            keep: 4,
            games: 3,
            points: USUAL_POINTS.to_vec(),
            layout: None,
        }
    }
}

impl Phase {
    /// Within the limits of the bot. `index`: its place among the phases.
    fn within_limits(&self, index: usize) -> Self {
        let source = &self.source;
        let first = source.first.clamp(1, MOST_ENTRANTS - 1);
        let lobby_size = self.lobby_size.clamp(2, 100);
        let points: Vec<_> = self
            .points
            .iter()
            .copied()
            .filter(|points| (0..=MOST_POINTS).contains(points))
            .take(MOST_POINT_PLACES)
            .collect();
        Self {
            kind: self.kind,
            name: self.name.trim().chars().take(LONGEST_PHASE_NAME).collect(),
            best_of: if self.kind.has_lobbies() || !BEST_OF.contains(&self.best_of) {
                1
            } else {
                self.best_of
            },
            final_best_of: self.final_best_of.filter(|sets| BEST_OF.contains(sets)),
            source: Source {
                // Always a phase before it: they never loop.
                phase: source
                    .phase
                    .and_then(|phase| Some(phase.min(index.checked_sub(1)?))),
                first,
                last: source.last.clamp(first + 1, MOST_ENTRANTS),
            },
            third_place: self.third_place,
            grand_final_reset: self.grand_final_reset,
            group_count: self.group_count.clamp(1, 32),
            legs: self.legs.clamp(1, 2),
            rounds: self.rounds.clamp(0, 15),
            lobby_size,
            keep: self.keep.clamp(1, lobby_size - 1),
            games: self.games.clamp(1, 20),
            points: if points.is_empty() {
                USUAL_POINTS.to_vec()
            } else {
                points
            },
            layout: self.layout.clone(),
        }
    }
}

pub fn within_limits<'a>(phases: impl Iterator<Item = &'a Phase>) -> Vec<Phase> {
    phases
        .enumerate()
        .map(|(index, phase)| phase.within_limits(index))
        .collect()
}

pub fn has_lobby_too_big_for_votes(phases: &[Phase]) -> bool {
    phases
        .iter()
        .any(|phase| phase.kind.has_lobbies() && phase.lobby_size > MOST_VOTE_CHOICES)
}

// ── The formats ready to use ────────────────────────────────────────────────

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Single,
    Double,
    Groups,
    Swiss,
    Points,
    Heats,
    GoldSilver,
    Consolation,
}

impl Format {
    pub const ALL: [Self; 8] = [
        Self::Single,
        Self::Double,
        Self::Groups,
        Self::Swiss,
        Self::Points,
        Self::Heats,
        Self::GoldSilver,
        Self::Consolation,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Double => "double",
            Self::Groups => "groups",
            Self::Swiss => "swiss",
            Self::Points => "points",
            Self::Heats => "heats",
            Self::GoldSilver => "gold_silver",
            Self::Consolation => "consolation",
        }
    }

    /// The texts of the names it gives to its phases.
    pub fn phase_names(self) -> &'static [&'static str] {
        match self {
            Self::GoldSilver => &["", "trn_preset_gold_name", "trn_preset_silver_name"],
            Self::Consolation => &["", "trn_preset_consolation_name"],
            _ => &[],
        }
    }

    /// Set for this many players: groups, slices and qualified fall right.
    pub fn phases(self, players: i64) -> Vec<Phase> {
        let alone = |kind| vec![Phase::of(kind)];
        let (groups, qualified) = group_plan(players);
        let in_groups = Phase {
            group_count: groups,
            ..Phase::of(PhaseKind::Groups)
        };
        match self {
            Self::Single => alone(PhaseKind::Single),
            Self::Double => alone(PhaseKind::Double),
            Self::Points => alone(PhaseKind::Points),
            Self::Heats => alone(PhaseKind::Heats),
            Self::Groups => vec![in_groups, Phase::after_first(1, qualified)],
            Self::GoldSilver => vec![
                in_groups,
                Phase::after_first(1, qualified),
                Phase::after_first(qualified + 1, qualified * 2),
            ],
            Self::Swiss => vec![
                Phase::of(PhaseKind::Swiss),
                Phase {
                    best_of: 3,
                    ..Phase::after_first(1, if players >= 16 { 8 } else { 4 })
                },
            ],
            Self::Consolation => vec![Phase::of(PhaseKind::Single), Phase::after_first(5, 8)],
        }
    }

    /// The one these phases still have the shape of: their settings may change,
    /// not their number, their kinds or where they take their players.
    pub fn of(phases: &[Phase]) -> Option<Self> {
        let shape = |phases: &[Phase]| -> Vec<_> {
            phases
                .iter()
                .map(|phase| (phase.kind.id(), phase.source.phase, phase.source.first == 1))
                .collect()
        };
        let wanted = shape(phases);
        Self::ALL
            .into_iter()
            .find(|format| shape(&format.phases(16)) == wanted)
    }

    /// What the guide answers. `is_duel`: one against one, else several in the
    /// same game; `everyone_several`: a player who lost plays again.
    pub fn advised(players: i64, is_duel: bool, everyone_several: bool) -> Self {
        match (is_duel, everyone_several) {
            (false, true) => Self::Points,
            (false, false) => Self::Heats,
            (true, false) => Self::Single,
            (true, true) if players <= 16 => Self::Double,
            (true, true) if players <= 64 => Self::Groups,
            (true, true) => Self::Swiss,
        }
    }
}

impl Phase {
    pub fn of(kind: PhaseKind) -> Self {
        let usual = Self::default();
        Self {
            kind,
            lobby_size: if kind == PhaseKind::Heats {
                8
            } else {
                usual.lobby_size
            },
            ..usual
        }
    }

    /// A bracket of these places of the first phase.
    fn after_first(first: i64, last: i64) -> Self {
        Self {
            source: Source {
                phase: Some(0),
                first,
                last,
            },
            ..Self::default()
        }
    }
}

/// Groups of about four, a power of two of them so that the bracket that follows
/// falls right; then how many qualify.
fn group_plan(players: i64) -> (i64, i64) {
    let wanted = (players.max(4) / 4).min(32);
    let groups = 1 << wanted.ilog2();
    (groups, if groups == 1 { 4 } else { groups * 2 })
}

// ── Where the players go ────────────────────────────────────────────────────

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

// ── What falls badly ────────────────────────────────────────────────────────

pub enum Trouble {
    Empty,
    /// The qualified don't share out between the groups.
    UnevenGroups {
        count: i64,
        groups: i64,
        last: i64,
    },
    /// The bracket starts with free passes.
    Byes {
        count: i64,
        byes: i64,
        last: i64,
    },
}

/// One at most for each phase, with the last place that solves it. The entrants
/// are what they are: only the slices of another phase are corrected.
pub fn troubles(phases: &[Phase], flow: &Flow) -> Vec<(usize, Trouble)> {
    phases
        .iter()
        .enumerate()
        .filter_map(|(index, phase)| Some((index, trouble(phases, flow, index, phase)?)))
        .collect()
}

fn trouble(phases: &[Phase], flow: &Flow, index: usize, phase: &Phase) -> Option<Trouble> {
    let count = flow.phases[index].plays;
    if count < 2 {
        return Some(Trouble::Empty);
    }
    let from = phase.source.phase?;
    let first = phase.source.first;
    let available = flow.phases[from].plays;
    let parent = &phases[from];
    if parent.kind == PhaseKind::Groups && first == 1 {
        let groups = parent.group_count.min((available / 2).max(1));
        if count % groups != 0 {
            let up = (count / groups + 1) * groups;
            let last = if up <= available { up } else { up - groups };
            return Some(Trouble::UnevenGroups {
                count,
                groups,
                last,
            });
        }
    }
    let up = next_power_of_two(count);
    if !phase.kind.is_bracket() || count <= 2 || up == count {
        return None;
    }
    let size = if first - 1 + up <= available {
        up
    } else {
        up / 2
    };
    Some(Trouble::Byes {
        count,
        byes: up - count,
        last: first - 1 + size,
    })
}

/// Two at least.
pub fn next_power_of_two(count: i64) -> i64 {
    (count.max(2) as u64).next_power_of_two() as i64
}

// ── The schema ──────────────────────────────────────────────────────────────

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
