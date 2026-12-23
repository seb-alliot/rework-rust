//! Playing the matches one by one, with the results the staff entered.
use runique::prelude::{HashMap, HashSet};

use super::{
    Entrant, Kind, LayoutState, Match, Stage, Status, Stored,
    phases::{Layout, Phase},
};

/// A place of a match: a player, a free pass, or a winner not known yet.
#[derive(Clone)]
pub struct Slot {
    pub entrant: Option<Entrant>,
    pub is_known: bool,
}

pub const EMPTY: Slot = Slot {
    entrant: None,
    is_known: true,
};
pub const PENDING: Slot = Slot {
    entrant: None,
    is_known: false,
};

impl Slot {
    /// A place kept for someone is shown, but isn't played yet.
    pub fn of(entrant: &Entrant) -> Self {
        Self {
            is_known: !entrant.placeholder,
            entrant: Some(entrant.clone()),
        }
    }

    pub fn of_maybe(entrant: Option<&Entrant>) -> Self {
        entrant.map_or(EMPTY, Self::of)
    }
}

/// Where a match is played.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub phase: usize,
    pub stage: &'a str,
    pub round: usize,
    pub position: usize,
}

pub struct Duel {
    pub played: Match,
    pub winner: Slot,
    pub loser: Slot,
}

/// Who wins without playing; `None` when both are there. When both gave up,
/// the best seed goes on.
fn forfeit_winner(one: &Entrant, two: &Entrant) -> Option<usize> {
    match (one.withdrawn, two.withdrawn) {
        (false, false) => None,
        (true, true) => Some(usize::from(one.seed > two.seed)),
        (first_left, _) => Some(usize::from(first_left)),
    }
}

/// The places of a lobby nobody played: in their order, who gave up last.
fn usual_places(members: &[Entrant]) -> Vec<i64> {
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|at| members[*at].withdrawn);
    let mut places = vec![0; members.len()];
    for (place, at) in order.into_iter().enumerate() {
        places[at] = place as i64 + 1;
    }
    places
}

/// Whether `places` are 1 to `size`, each once.
fn are_places(places: &[i64], size: usize) -> bool {
    let each: HashSet<i64> = places.iter().copied().collect();
    places.len() == size
        && each.len() == size
        && each.iter().all(|place| (1..=size as i64).contains(place))
}

type Key = (i32, String, i32, i32);

/// The matches of a tournament, numbered as they are played.
pub struct Play<'a> {
    number: i64,
    results: HashMap<Key, &'a Stored>,
}

impl<'a> Play<'a> {
    pub fn with(results: &'a [Stored]) -> Self {
        let results = results.iter().map(|stored| {
            let stage = stored.stage.clone();
            let key = (stored.phase, stage, stored.round, stored.position);
            (key, stored)
        });
        Self {
            number: 0,
            results: results.collect(),
        }
    }

    fn open(
        &mut self,
        place: Place<'_>,
        kind: Kind,
        best_of: i64,
        slots: Vec<Option<Entrant>>,
    ) -> Match {
        self.number += 1;
        Match {
            phase: place.phase,
            stage: place.stage.to_string(),
            round: place.round,
            position: place.position,
            number: self.number,
            kind,
            best_of,
            slots,
            scores: None,
            winner: None,
            status: Status::Waiting,
            forfeit: false,
            schedule: None,
        }
    }

    /// The scores entered for the match, while its players are the same.
    fn scores(&self, place: Place<'_>, players: &[&str]) -> Option<&'a [i64]> {
        let stage = place.stage.to_string();
        let number = |number: usize| i32::try_from(number).ok();
        let (phase, round) = (number(place.phase)?, number(place.round)?);
        let key = (phase, stage, round, number(place.position)?);
        let stored = *self.results.get(&key)?;
        let same = Iterator::eq(
            stored.entrant_ids.iter().map(String::as_str),
            players.iter().copied(),
        );
        same.then_some(stored.scores.as_slice())
    }

    pub fn duel(&mut self, place: Place<'_>, one: &Slot, two: &Slot, best_of: i64) -> Duel {
        let slots = vec![one.entrant.clone(), two.entrant.clone()];
        let mut played = self.open(place, Kind::Duel, best_of, slots);
        let unknown = |played| Duel {
            played,
            winner: PENDING,
            loser: PENDING,
        };
        if !one.is_known || !two.is_known {
            return unknown(played);
        }
        let (Some(first), Some(second)) = (&one.entrant, &two.entrant) else {
            played.status = Status::Bye;
            played.winner = match (&one.entrant, &two.entrant) {
                (Some(_), _) => Some(0),
                (None, Some(_)) => Some(1),
                (None, None) => None,
            };
            let passes = if one.entrant.is_some() { one } else { two };
            return Duel {
                played,
                winner: passes.clone(),
                loser: EMPTY,
            };
        };

        played.status = Status::Ready;
        let need = best_of / 2 + 1;
        let entered = match self.scores(place, &[&first.id, &second.id]) {
            Some([a, b]) if *a >= need && a > b => Some((vec![*a, *b], 0)),
            Some([a, b]) if *b >= need && b > a => Some((vec![*a, *b], 1)),
            _ => None,
        };
        // A result counts before a forfeit, played earlier or entered anyway.
        let winner = match entered {
            Some((scores, winner)) => {
                played.scores = Some(scores);
                winner
            }
            None => {
                let Some(winner) = forfeit_winner(first, second) else {
                    return unknown(played);
                };
                played.forfeit = true;
                winner
            }
        };
        played.winner = Some(winner);
        played.status = Status::Done;
        let (winner, loser) = if winner == 0 { (one, two) } else { (two, one) };
        Duel {
            played,
            winner: winner.clone(),
            loser: loser.clone(),
        }
    }

    /// A game of a lobby: the staff enters the place of each one, unless one
    /// player at most is left.
    pub fn heat(&mut self, place: Place<'_>, members: &[Entrant]) -> Match {
        let slots = members.iter().cloned().map(Some).collect();
        let mut heat = self.open(place, Kind::Heat, 1, slots);
        if members.iter().any(|member| member.placeholder) {
            return heat;
        }
        heat.status = Status::Ready;
        let ids: Vec<&str> = members.iter().map(|member| member.id.as_str()).collect();
        let entered = self
            .scores(place, &ids)
            .filter(|places| are_places(places, members.len()));
        let present = members.iter().filter(|member| !member.withdrawn).count();
        let scores = match entered {
            Some(places) => places.to_vec(),
            None if members.len() > 1 && present <= 1 => {
                heat.forfeit = true;
                usual_places(members)
            }
            None => return heat,
        };
        heat.winner = scores.iter().position(|place| *place == 1);
        heat.scores = Some(scores);
        heat.status = Status::Done;
        heat
    }
}

/// How well each player finished, the higher the better; missing for those
/// who still play.
pub type Keys = HashMap<String, i64>;

/// What a phase gives.
pub struct Outcome {
    pub stages: Vec<Stage>,
    pub keys: Keys,
    /// Everybody from the first to the last, once the phase is over.
    pub order: Option<Vec<Entrant>>,
    pub layout: LayoutState,
}

/// A phase about to be played, with its entrants by seed.
pub struct Input<'a> {
    pub index: usize,
    pub phase: &'a Phase,
    pub entrants: &'a [Entrant],
}

impl Input<'_> {
    pub fn at<'a>(&self, stage: &'a str, round: usize, position: usize) -> Place<'a> {
        Place {
            phase: self.index,
            stage,
            round,
            position,
        }
    }
}

/// 1 and those who finished ahead, those who still play included: they will.
pub fn place_in(ids: &[&str], keys: &Keys, id: &str) -> Option<i64> {
    let key = keys.get(id)?;
    let ahead = ids
        .iter()
        .filter(|other| keys.get(**other).is_none_or(|other| other > key));
    Some(ahead.count() as i64 + 1)
}

/// Everybody by key, then by seed; `None` when someone still plays.
pub fn order_by(entrants: &[Entrant], keys: &Keys) -> Option<Vec<Entrant>> {
    let mut order: Vec<(i64, &Entrant)> = entrants
        .iter()
        .map(|entrant| Some((*keys.get(&entrant.id)?, entrant)))
        .collect::<Option<_>>()?;
    order.sort_by_key(|(key, entrant)| (-key, entrant.seed));
    Some(
        order
            .into_iter()
            .map(|(_, entrant)| entrant.clone())
            .collect(),
    )
}

/// A layout with the entrants it names.
pub struct Picked {
    pub rooms: Option<Vec<Vec<Option<Entrant>>>>,
    pub state: LayoutState,
}

impl Picked {
    /// The rooms of a layout without empty places.
    pub fn full_rooms(&self) -> Option<Vec<Vec<Entrant>>> {
        let rooms = self.rooms.as_ref()?.iter();
        Some(
            rooms
                .map(|room| room.iter().flatten().cloned().collect())
                .collect(),
        )
    }
}

/// The layout, when `fits` takes each of its rooms and they hold each entrant
/// once.
fn picked(
    layout: Option<&Layout>,
    entrants: &[Entrant],
    fits: impl Fn(&[Option<String>]) -> bool,
) -> Picked {
    let Some(layout) = layout else {
        return Picked {
            rooms: None,
            state: LayoutState::Auto,
        };
    };
    let by_id: HashMap<&str, &Entrant> = entrants
        .iter()
        .filter(|entrant| !entrant.placeholder)
        .map(|entrant| (entrant.id.as_str(), entrant))
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut place = |id: &'_ Option<String>| -> Option<Option<Entrant>> {
        let Some(id) = id else {
            return Some(None);
        };
        let entrant = *by_id.get(id.as_str())?;
        seen.insert(entrant.id.as_str())
            .then(|| Some(entrant.clone()))
    };
    let rooms: Option<Vec<Vec<Option<Entrant>>>> = layout
        .iter()
        .map(|room| {
            if fits(room) {
                room.iter().map(&mut place).collect()
            } else {
                None
            }
        })
        .collect();
    let rooms = rooms.filter(|_| seen.len() == entrants.len());
    let state = if rooms.is_some() {
        LayoutState::Manual
    } else {
        LayoutState::Ignored
    };
    Picked { rooms, state }
}

/// Matches of two places, one of them empty at most.
pub fn picked_pairs(input: &Input<'_>) -> Picked {
    picked(input.phase.layout.as_ref(), input.entrants, |room| {
        room.len() == 2 && room.iter().any(Option::is_some)
    })
}

/// Groups or lobbies of at least `smallest` players.
pub fn picked_rooms(input: &Input<'_>, smallest: usize) -> Picked {
    picked(input.phase.layout.as_ref(), input.entrants, |room| {
        room.len() >= smallest && room.iter().all(Option::is_some)
    })
}
