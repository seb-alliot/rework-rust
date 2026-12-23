//! Lobbies, where many play the same game: points added over several games, or
//! rounds that only the first of each lobby get through.
use runique::prelude::HashMap;

use super::{
    Entrant, Match, Row, Stage, StageKind, Status,
    play::{Input, Keys, Outcome, Play, order_by, picked_rooms},
    tally::Tally,
};
use crate::guild::events::tournament::seeding::serpentine;

pub const POINTS: &str = "P";
pub const HEATS: &str = "H";
/// Each round puts players out: there are never that many.
const MOST_ROUNDS: usize = 64;
/// The largest whole number of JavaScript: the seed of a place not taken yet,
/// before it gets its rank.
const LAST_SEED: i64 = 9_007_199_254_740_991;

/// Lobbies of `size` players at most, of an even level.
fn split(players: Vec<Entrant>, size: i64) -> Vec<Vec<Entrant>> {
    let size = usize::try_from(size).unwrap_or(1);
    let count = players.len().div_ceil(Ord::max(size, 1));
    serpentine(players, count)
}

/// The same lobbies for every game, the points of each place added up.
pub fn play_points(
    play: &mut Play<'_>,
    input: &Input<'_>,
    lobby_size: i64,
    games: i64,
    points: &[i64],
) -> Outcome {
    let picked = picked_rooms(input, 1);
    let lobbies = picked
        .full_rooms()
        .unwrap_or_else(|| split(input.entrants.to_vec(), lobby_size));
    let mut rounds: Vec<Vec<Match>> = Vec::new();
    for game in 1..=usize::try_from(games).unwrap_or(0) {
        let mut heats = Vec::new();
        for (position, members) in lobbies.iter().enumerate() {
            heats.push(play.heat(input.at(POINTS, game, position), members));
        }
        rounds.push(heats);
    }

    let mut scores: HashMap<&str, (Tally, i64)> = HashMap::new();
    let played = rounds.iter().flatten();
    for heat in played.filter(|heat| heat.status == Status::Done) {
        let places = heat.scores.iter().flatten();
        for (place, entrant) in places.zip(heat.slots.iter().flatten()) {
            let (tally, total) = scores.entry(&entrant.id).or_default();
            tally.played += 1;
            tally.wins += i64::from(*place == 1);
            let at = usize::try_from(place - 1).ok();
            *total += at.and_then(|at| points.get(at)).unwrap_or(&0);
        }
    }
    let of = |entrant: &Entrant| {
        let score = scores.get(entrant.id.as_str());
        score.copied().unwrap_or_default()
    };
    let mut order = input.entrants.to_vec();
    order.sort_by_key(|entrant| {
        let (tally, total) = of(entrant);
        (-total, -tally.wins, entrant.seed)
    });
    let table = order
        .iter()
        .enumerate()
        .map(|(at, entrant)| {
            let (tally, points) = of(entrant);
            Row {
                entrant: entrant.clone(),
                rank: at + 1,
                tally,
                points,
                buchholz: 0,
            }
        })
        .collect();

    let is_over = rounds.iter().flatten().all(Match::is_settled);
    let keys: Keys = order
        .iter()
        .enumerate()
        .filter(|_| is_over)
        .map(|(at, entrant)| (entrant.id.clone(), -(at as i64)))
        .collect();
    let stage = Stage {
        id: POINTS.to_string(),
        kind: StageKind::Points,
        rounds,
        table: Some(table),
    };
    Outcome {
        stages: vec![stage],
        keys,
        order: is_over.then_some(order),
        layout: picked.state,
    }
}

/// The `keep` first of each lobby go on; the lobby that holds everybody left
/// is the last one. A lobby of one player isn't played. The round reached
/// counts first, then the place in the last lobby.
pub fn play_heats(play: &mut Play<'_>, input: &Input<'_>, lobby_size: i64, keep: i64) -> Outcome {
    let picked = picked_rooms(input, 1);
    let mut keys = Keys::new();
    let mut rounds: Vec<Vec<Match>> = Vec::new();
    let mut lobbies = picked
        .full_rooms()
        .unwrap_or_else(|| split(input.entrants.to_vec(), lobby_size));

    for round in 1..=MOST_ROUNDS {
        let is_last = lobbies.len() == 1;
        let mut heats = Vec::new();
        // Who goes on, with their place in their lobby.
        let mut left: Vec<(i64, Entrant)> = Vec::new();
        for (position, members) in lobbies.iter().enumerate() {
            if let ([alone], false) = (members.as_slice(), is_last) {
                left.push((1, alone.clone()));
                continue;
            }
            let heat = play.heat(input.at(HEATS, round, position), members);
            let keep = if is_last {
                0
            } else {
                Ord::min(keep, members.len() as i64 - 1)
            };
            match heat.scores.as_ref() {
                Some(places) => {
                    for (place, entrant) in places.iter().zip(members) {
                        if *place <= keep {
                            left.push((*place, entrant.clone()));
                        } else {
                            keys.insert(entrant.id.clone(), round as i64 * 1000 - place);
                        }
                    }
                }
                None => left.extend((0..keep).map(|at| {
                    let index = input.index;
                    let kept = Entrant {
                        id: format!("?h{index}-{round}-{position}-{at}"),
                        name: String::new(),
                        seed: LAST_SEED,
                        placeholder: true,
                        withdrawn: false,
                    };
                    (at + 1, kept)
                })),
            }
            heats.push(heat);
        }
        rounds.push(heats);
        if is_last {
            break;
        }
        // The first of each lobby, then the second ones… A place not taken yet
        // gets its rank among those who go on.
        left.sort_by_key(|(place, entrant)| (*place, entrant.seed));
        let next = left.into_iter().enumerate().map(|(rank, (_, entrant))| {
            let seed = if entrant.placeholder {
                rank as i64 + 1
            } else {
                entrant.seed
            };
            Entrant { seed, ..entrant }
        });
        lobbies = split(next.collect(), lobby_size);
    }

    let stage = Stage {
        id: HEATS.to_string(),
        kind: StageKind::Heats,
        rounds,
        table: None,
    };
    Outcome {
        stages: vec![stage],
        order: order_by(input.entrants, &keys),
        keys,
        layout: picked.state,
    }
}
