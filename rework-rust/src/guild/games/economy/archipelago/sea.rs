//! The map of a sea, computed from its seed as the bot does (`archipelagoMap.ts`): each
//! draw comes in the same order, or the islands would move.
use std::collections::{BTreeMap, HashMap, HashSet};

use super::{
    hexagons::{Cell, START},
    rules::{IslandKind, Size, Theme},
    seeded::Seeded,
};

/// The least between two centers, for a channel to pass between two islands.
const ISLAND_SPACING: i32 = 5;
const CELLS_PER_ISLAND: f64 = 34.0;
const ISLAND_TRIES: usize = 4000;
const OPEN_TRIES: usize = 100;
/// From the start to the first village; no island is nearer.
const HOME_DISTANCE: i32 = 4;
const CELLS_PER_STORM: f64 = 55.0;
/// The part of the radius to sail before a kraken.
const LAIR_DEPTH: f64 = 0.5;
const LAIR_SPACING: i32 = 12;
const LAIR_SALT: u32 = 0x6b72_616b;

const NAME_STARTS: [&str; 20] = [
    "Av", "Bel", "Cor", "Dal", "El", "Fa", "Gal", "Hel", "Is", "Kor", "Lu", "Mar", "Nor", "Or",
    "Pel", "Sal", "Ta", "Ver", "Ys", "Zel",
];
const NAME_MIDDLES: [&str; 10] = ["a", "e", "i", "o", "ara", "ela", "ori", "ani", "eva", "ilo"];
const NAME_ENDS: [&str; 10] = [
    "lis", "ra", "ndor", "via", "mar", "nne", "ros", "th", "zur", "lia",
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Water {
    Calm,
    Current,
    Storm,
    Wreck,
}

/// What a cell holds: the rank of its island, or water.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ground {
    Land(usize),
    Sea(Water),
}

pub(super) struct Island {
    pub(super) kind: IslandKind,
    pub(super) name: String,
    pub(super) center: Cell,
}

impl Island {
    /// How far from its center the land goes: a treasure takes one cell.
    pub(super) fn radius(&self) -> i32 {
        i32::from(self.kind != IslandKind::Treasure)
    }
}

pub(super) struct Sea {
    pub(super) seed: u32,
    pub(super) size: Size,
    pub(super) theme: Theme,
    pub(super) name: String,
    pub(super) cells: BTreeMap<Cell, Ground>,
    /// The first one is the village of the start: the town.
    pub(super) islands: Vec<Island>,
    /// The middle of the seven cells each kraken holds.
    pub(super) lairs: Vec<Cell>,
}

impl Sea {
    pub(super) fn of(seed: u32, size: Size, theme: Theme) -> Self {
        let mut chance = Seeded::new(seed);
        let mut taken = HashSet::new();
        let name = new_name(&mut chance, &mut taken);
        let radius = size.rules().radius;
        let cells: BTreeMap<_, _> = START
            .within(radius)
            .map(|cell| (cell, Ground::Sea(Water::Calm)))
            .collect();
        let total = cells.len() as f64;

        let centers = centers(&mut chance, radius, total);
        let kinds = kinds(&mut chance, &centers, theme);
        let islands = centers
            .into_iter()
            .zip(kinds)
            .map(|(center, kind)| Island {
                kind,
                name: new_name(&mut chance, &mut taken),
                center,
            })
            .collect();
        let mut sea = Self {
            seed,
            size,
            theme,
            name,
            cells,
            islands,
            lairs: Vec::new(),
        };
        for (rank, island) in sea.islands.iter().enumerate() {
            for cell in island.center.within(island.radius()) {
                sea.cells.insert(cell, Ground::Land(rank));
            }
        }

        let trails = |per_cells: f64| (total / per_cells).round() as usize;
        sea.scatter(&mut chance, Water::Storm, trails(CELLS_PER_STORM), (2, 5));
        let currents = trails(theme.cells_per_current());
        sea.scatter(&mut chance, Water::Current, currents, (2, 4));
        let wrecks = trails(theme.cells_per_wreck());
        sea.scatter(&mut chance, Water::Wreck, wrecks, (1, 1));
        sea.place_krakens();
        sea
    }

    fn is_open(&self, cell: Cell) -> bool {
        self.cells.get(&cell) == Some(&Ground::Sea(Water::Calm)) && START.distance(cell) > 1
    }

    fn is_water(&self, cell: Cell) -> bool {
        matches!(self.cells.get(&cell), Some(Ground::Sea(_)))
    }

    /// Lays `count` trails of `kind`, each on a few neighboring cells.
    fn scatter(&mut self, chance: &mut Seeded, kind: Water, count: usize, length: (usize, usize)) {
        let keys: Vec<Cell> = self.cells.keys().copied().collect();
        for _ in 0..count {
            let mut next =
                (0..OPEN_TRIES).find_map(|_| chance.pick(&keys).filter(|cell| self.is_open(*cell)));
            // Drawn even when no open cell was found.
            let steps = length.0 + chance.below(length.1 - length.0 + 1);
            for _ in 0..steps {
                let Some(cell) = next else { break };
                self.cells.insert(cell, Ground::Sea(kind));
                let around: Vec<Cell> = cell
                    .neighbors()
                    .into_iter()
                    .filter(|cell| self.is_open(*cell))
                    .collect();
                next = if around.is_empty() {
                    None
                } else {
                    chance.pick(&around)
                };
            }
        }
    }

    /// Drawn apart from the rest. The water around a kraken is calm again.
    fn place_krakens(&mut self) {
        let rules = self.size.rules();
        let nearest = f64::from(rules.radius) * LAIR_DEPTH;
        let mut spots: Vec<Cell> = self
            .cells
            .keys()
            .copied()
            .filter(|cell| {
                f64::from(START.distance(*cell)) >= nearest
                    && cell.within(2).all(|around| self.is_water(around))
            })
            .collect();
        let mut chance = Seeded::new(self.seed ^ LAIR_SALT);
        while self.lairs.len() < rules.lairs
            && let Some(lair) = chance.pick(&spots)
        {
            self.lairs.push(lair);
            for cell in lair.within(1) {
                self.cells.insert(cell, Ground::Sea(Water::Calm));
            }
            spots.retain(|cell| cell.distance(lair) >= LAIR_SPACING);
        }
    }

    /// Calm water away from the krakens, where the whale and the prowlers are.
    pub(super) fn quiet_waters(&self) -> Vec<Cell> {
        self.cells
            .iter()
            .filter(|(_, ground)| **ground == Ground::Sea(Water::Calm))
            .map(|(cell, _)| *cell)
            .filter(|cell| self.lairs.iter().all(|lair| lair.distance(*cell) > 1))
            .collect()
    }
}

/// A name no other island of the sea has.
fn new_name(chance: &mut Seeded, taken: &mut HashSet<String>) -> String {
    loop {
        let name: String = [&NAME_STARTS[..], &NAME_MIDDLES, &NAME_ENDS]
            .into_iter()
            .filter_map(|parts| chance.pick(parts))
            .collect();
        if taken.insert(name.clone()) {
            return name;
        }
    }
}

fn centers(chance: &mut Seeded, radius: i32, total: f64) -> Vec<Cell> {
    let around: Vec<Cell> = START
        .within(HOME_DISTANCE)
        .filter(|cell| START.distance(*cell) == HOME_DISTANCE)
        .collect();
    let mut centers: Vec<Cell> = chance.pick(&around).into_iter().collect();
    let candidates: Vec<Cell> = START.within(radius - 2).collect();
    let wanted = (total / CELLS_PER_ISLAND).round() as usize;
    for _ in 0..ISLAND_TRIES {
        if centers.len() >= wanted {
            break;
        }
        let Some(center) = chance.pick(&candidates) else {
            break;
        };
        if START.distance(center) >= HOME_DISTANCE
            && centers
                .iter()
                .all(|other| other.distance(center) >= ISLAND_SPACING)
        {
            centers.push(center);
        }
    }
    centers
}

/// The kind of each island. The first one, near the start, is always a village; villages
/// and lighthouses are spread out, the others drawn.
fn kinds(chance: &mut Seeded, centers: &[Cell], theme: Theme) -> Vec<IslandKind> {
    let mut kinds: HashMap<Cell, IslandKind> = centers
        .first()
        .map(|first| (*first, IslandKind::Village))
        .into_iter()
        .collect();
    for (kind, share) in theme.islands() {
        let quota = ((centers.len() as f64 * share).round() as usize).max(1);
        let is_spread = matches!(kind, IslandKind::Village | IslandKind::Lighthouse);
        for _ in usize::from(kind == IslandKind::Village)..quota {
            let free: Vec<Cell> = centers
                .iter()
                .copied()
                .filter(|center| !kinds.contains_key(center))
                .collect();
            let same: Vec<Cell> = centers
                .iter()
                .copied()
                .filter(|center| kinds.get(center) == Some(&kind))
                .collect();
            let gap = |center: &Cell| same.iter().map(|other| other.distance(*center)).min();
            let center = if free.is_empty() {
                None
            } else if is_spread && !same.is_empty() {
                // The first of the farthest: `max_by_key` keeps the last one.
                free.iter().rev().copied().max_by_key(gap)
            } else {
                chance.pick(&free)
            };
            let Some(center) = center else { break };
            kinds.insert(center, kind);
        }
    }
    let kind_of = |center| kinds.get(center).copied().unwrap_or(IslandKind::Forest);
    centers.iter().map(kind_of).collect()
}
