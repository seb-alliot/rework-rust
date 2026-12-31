//! The stages where a defeat sends a player out.
use std::collections::HashMap;

use super::{
    Entrant, Stage,
    matches::{Board, EMPTY, Match, PENDING, Slot, Tree, filled},
    settings::Settings,
};
use crate::tournament::seeding::{bracket_size, seed_order};

/// A direct elimination tree over places already in order (a power of two).
fn elimination_stage(
    board: &mut Board,
    stage: &str,
    slots: Vec<Slot>,
    best_of: u32,
    final_best_of: Option<u32>,
) -> Tree {
    let total = slots.len().trailing_zeros() as usize;
    let mut rounds = Vec::with_capacity(total);
    let mut losers = Vec::with_capacity(total);
    let mut current = slots;
    for round in 1..=total {
        let round_best_of = match final_best_of {
            Some(final_best_of) if round == total => final_best_of,
            _ => best_of,
        };
        let mut matches = Vec::new();
        let mut next = Vec::new();
        let mut round_losers = Vec::new();
        for (position, [one, two]) in current.as_chunks().0.iter().enumerate() {
            let played = board.play(stage, round, position, one, two, round_best_of);
            matches.push(played.shown);
            next.push(played.winner);
            round_losers.push(played.loser);
        }
        rounds.push(matches);
        losers.push(round_losers);
        current = next;
    }
    Tree {
        rounds,
        champion: current.into_iter().next().unwrap_or(PENDING),
        losers,
    }
}

fn bracket(id: &str, rounds: Vec<Vec<Match>>) -> Stage {
    Stage {
        id: id.to_string(),
        kind: "bracket",
        rounds,
        table: None,
    }
}

/// A plain direct elimination: the main tree, or the finals after the groups.
pub(super) fn knockout(
    board: &mut Board,
    stage: &str,
    slots: Vec<Slot>,
    settings: &Settings,
) -> Vec<Stage> {
    let main = elimination_stage(
        board,
        stage,
        slots,
        settings.best_of,
        settings.final_best_of,
    );
    let total = main.rounds.len();
    for (round, round_losers) in main.losers.iter().enumerate() {
        for slot in round_losers {
            board.eliminate(slot, (round + 1) as f64);
        }
    }
    board.eliminate(&main.champion, (total + 1) as f64);

    let third = (settings.third_place && total >= 2).then(|| {
        let semi_losers = &main.losers[total - 2];
        let third = board.play(
            "P3",
            1,
            0,
            &semi_losers[0],
            &semi_losers[1],
            settings.best_of,
        );
        // The winner goes just above the loser, who keeps the key of a
        // semi-finalist.
        board.eliminate(&third.winner, total as f64 - 0.5);
        third.shown
    });
    let mut stages = vec![bracket(stage, main.rounds)];
    if let Some(third) = third {
        stages.push(bracket("P3", vec![vec![third]]));
    }
    stages
}

pub(super) fn bracket_slots(entrants: &[Entrant]) -> Vec<Slot> {
    let by_seed: HashMap<usize, &Entrant> = entrants
        .iter()
        .filter_map(|entrant| Some((usize::try_from(entrant.seed).ok()?, entrant)))
        .collect();
    let highest = by_seed.keys().copied().max().unwrap_or(0);
    seed_order(bracket_size(highest))
        .into_iter()
        .map(|seed| by_seed.get(&seed).map_or(EMPTY, |entrant| filled(entrant)))
        .collect()
}

pub(super) fn double_elimination(
    board: &mut Board,
    entrants: &[Entrant],
    settings: &Settings,
) -> Vec<Stage> {
    let winners = elimination_stage(board, "W", bracket_slots(entrants), settings.best_of, None);
    let depth = winners.losers.len();
    let mut rounds: Vec<Vec<Match>> = Vec::new();
    let mut current: Vec<Slot> = winners.losers.first().cloned().unwrap_or_default();

    // The losers' tree: a round between survivors, then a round where the
    // losers of the main tree's next round come in, crossed to avoid rematches.
    let mut play_round = |board: &mut Board, pairs: Vec<(Slot, Slot)>| -> Vec<Slot> {
        let round = rounds.len() + 1;
        let mut matches = Vec::with_capacity(pairs.len());
        let mut winners = Vec::with_capacity(pairs.len());
        for (position, (first, second)) in pairs.iter().enumerate() {
            let played = board.play("L", round, position, first, second, settings.best_of);
            board.eliminate(&played.loser, round as f64);
            matches.push(played.shown);
            winners.push(played.winner);
        }
        rounds.push(matches);
        winners
    };
    let paired = |slots: &[Slot]| -> Vec<(Slot, Slot)> {
        slots
            .as_chunks()
            .0
            .iter()
            .map(|[one, two]| (one.clone(), two.clone()))
            .collect()
    };

    if depth >= 2 {
        current = play_round(board, paired(&current));
        for round in 2..=depth {
            let drops = winners.losers[round - 1].iter().rev().cloned();
            let pairs = current.iter().cloned().zip(drops).collect();
            current = play_round(board, pairs);
            if round < depth {
                current = play_round(board, paired(&current));
            }
        }
    }

    let challenger = current.into_iter().next().unwrap_or(PENDING);
    let best_of = settings.final_best_of.unwrap_or(settings.best_of);
    let last = board.play("GF", 1, 0, &winners.champion, &challenger, best_of);
    board.eliminate(&last.loser, (rounds.len() + 1) as f64);
    board.eliminate(&last.winner, (rounds.len() + 2) as f64);
    vec![
        bracket("W", winners.rounds),
        bracket("L", rounds),
        bracket("GF", vec![vec![last.shown]]),
    ]
}
