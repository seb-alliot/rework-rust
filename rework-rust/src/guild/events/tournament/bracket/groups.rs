//! The stage in groups, and its rankings.
use std::{cmp::Ordering, collections::HashMap};

use runique::prelude::Serialize;

use super::{
    Entrant, Stage, Status,
    elimination::knockout,
    matches::{Board, EMPTY, Match, PENDING, filled},
    settings::Settings,
};
use crate::tournament::seeding::{bracket_size, round_robin, seed_order, serpentine};

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tally {
    wins: i64,
    losses: i64,
    sets_won: i64,
    sets_lost: i64,
}

#[derive(Serialize)]
pub(crate) struct GroupRow {
    pub(super) entrant: Entrant,
    rank: usize,
    #[serde(flatten)]
    tally: Tally,
}

pub(super) fn tally<'a>(matches: impl Iterator<Item = &'a Match>) -> HashMap<String, Tally> {
    let mut totals: HashMap<String, Tally> = HashMap::new();
    for played in matches {
        let (Some(one), Some(two)) = (&played.player1, &played.player2) else {
            continue;
        };
        if played.status != Status::Done {
            continue;
        }
        let (score1, score2) = (i64::from(played.score1), i64::from(played.score2));
        let first_won = played.winner == Some(1);
        let first = totals.entry(one.id.clone()).or_default();
        first.sets_won += score1;
        first.sets_lost += score2;
        if first_won {
            first.wins += 1;
        } else {
            first.losses += 1;
        }
        let second = totals.entry(two.id.clone()).or_default();
        second.sets_won += score2;
        second.sets_lost += score1;
        if first_won {
            second.losses += 1;
        } else {
            second.wins += 1;
        }
    }
    totals
}

/// The best record first: wins, then the difference of sets, then the sets
/// won, then the seed.
pub(super) fn by_record(
    totals: &HashMap<String, Tally>,
    first: &Entrant,
    second: &Entrant,
) -> Ordering {
    let one = totals.get(&first.id).copied().unwrap_or_default();
    let two = totals.get(&second.id).copied().unwrap_or_default();
    two.wins
        .cmp(&one.wins)
        .then((two.sets_won - two.sets_lost).cmp(&(one.sets_won - one.sets_lost)))
        .then(two.sets_won.cmp(&one.sets_won))
        .then(first.seed.cmp(&second.seed))
}

pub(super) fn group_stage(
    board: &mut Board,
    entrants: &[Entrant],
    settings: &Settings,
) -> Vec<Stage> {
    let mut sorted: Vec<Entrant> = entrants.to_vec();
    sorted.sort_by_key(|entrant| entrant.seed);
    let wanted = usize::try_from(settings.group_count).unwrap_or(1);
    let group_count = Ord::min(wanted, Ord::max(1, sorted.len() / 2));
    // There and back: A B C C B A… to even the level of the groups.
    let groups = serpentine(sorted, group_count);

    let mut stages = Vec::new();
    let mut ranked: Vec<Vec<Entrant>> = Vec::new();
    let mut all_complete = true;
    for (at, members) in groups.iter().enumerate() {
        let stage = format!("G{at}");
        let rounds: Vec<Vec<Match>> = round_robin(members.len())
            .into_iter()
            .enumerate()
            .map(|(day, pairs)| {
                pairs
                    .into_iter()
                    .enumerate()
                    .map(|(position, (first, second))| {
                        let first = filled(&members[first]);
                        let second = filled(&members[second]);
                        board
                            .play(&stage, day + 1, position, &first, &second, settings.best_of)
                            .shown
                    })
                    .collect()
            })
            .collect();
        let totals = tally(rounds.iter().flatten());
        let mut order = members.clone();
        order.sort_by(|first, second| by_record(&totals, first, second));
        let complete = rounds
            .iter()
            .flatten()
            .all(|played| played.status == Status::Done);
        all_complete = all_complete && complete;
        let table = order
            .iter()
            .enumerate()
            .map(|(rank, entrant)| GroupRow {
                entrant: entrant.clone(),
                rank: rank + 1,
                tally: totals.get(&entrant.id).copied().unwrap_or_default(),
            })
            .collect();
        ranked.push(order);
        stages.push(Stage {
            id: stage,
            kind: "group",
            rounds,
            table: Some(table),
        });
    }

    let smallest = groups.iter().map(Vec::len).min().unwrap_or(0);
    let qualifiers = Ord::min(
        usize::try_from(settings.group_qualifiers).unwrap_or(0),
        smallest,
    );
    let playoff_size = qualifiers * group_count;
    // While the groups play, nobody has a place and the finals wait.
    if all_complete {
        // Outside the finals, the place follows the rank in the group, tied
        // between groups.
        for order in &ranked {
            for (rank, entrant) in order.iter().enumerate() {
                if rank >= qualifiers || playoff_size < 2 {
                    let key = -((rank * group_count) as f64) - 1.0;
                    board.elimination.insert(entrant.id.clone(), key);
                }
            }
        }
    }

    if playoff_size >= 2 {
        // A1, B1, C1… then A2, B2…: the first of each group take the best seeds.
        let seeded: Vec<&Entrant> = (0..qualifiers)
            .flat_map(|rank| ranked.iter().map(move |order| &order[rank]))
            .collect();
        let slots = seed_order(bracket_size(playoff_size))
            .into_iter()
            .map(|seed| match seeded.get(seed - 1) {
                None => EMPTY,
                Some(entrant) if all_complete => filled(entrant),
                Some(_) => PENDING,
            })
            .collect();
        stages.extend(knockout(board, "PO", slots, settings));
    }
    stages
}
