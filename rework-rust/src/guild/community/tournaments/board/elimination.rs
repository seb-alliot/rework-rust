//! Knockout phases, where one defeat or two put a player out.
use runique::prelude::HashMap;

use super::{
    Entrant, LayoutState, Match, Stage, StageKind, Status,
    play::{EMPTY, Input, Keys, Outcome, PENDING, Play, Slot, order_by, picked_pairs},
};
use guild_events::tournament::seeding::{bracket_size, seed_order};

struct Bracket {
    rounds: Vec<Vec<Match>>,
    champion: Slot,
    /// The losers of each round.
    losers: Vec<Vec<Slot>>,
}

/// Plays a bracket on places already in order, a power of two of them.
fn play_bracket(
    play: &mut Play<'_>,
    input: &Input<'_>,
    slots: Vec<Slot>,
    final_best_of: Option<i64>,
) -> Bracket {
    let mut rounds = Vec::new();
    let mut losers = Vec::new();
    let mut current = slots;
    while current.len() > 1 {
        let best_of = final_best_of
            .filter(|_| current.len() == 2)
            .unwrap_or(input.phase.best_of);
        let round = rounds.len() + 1;
        let (mut matches, mut next, mut lost) = (Vec::new(), Vec::new(), Vec::new());
        for (position, [one, two]) in current.as_chunks().0.iter().enumerate() {
            let place = input.at("W", round, position);
            let duel = play.duel(place, one, two, best_of);
            matches.push(duel.played);
            next.push(duel.winner);
            lost.push(duel.loser);
        }
        rounds.push(matches);
        losers.push(lost);
        current = next;
    }
    Bracket {
        rounds,
        champion: current.pop().unwrap_or(PENDING),
        losers,
    }
}

/// The places of the first round: those the staff picked, else the seeds in
/// their usual order.
fn first_slots(input: &Input<'_>) -> (Vec<Slot>, LayoutState) {
    let picked = picked_pairs(input);
    if let Some(rooms) = &picked.rooms {
        let rooms = rooms.iter().flatten();
        let mut slots: Vec<Slot> = rooms
            .map(|entrant| Slot::of_maybe(entrant.as_ref()))
            .collect();
        slots.resize(bracket_size(slots.len()), EMPTY);
        return (slots, picked.state);
    }
    let by_seed: HashMap<i64, &Entrant> = input
        .entrants
        .iter()
        .map(|entrant| (entrant.seed, entrant))
        .collect();
    // The entrants of a phase are numbered from 1.
    let slots = seed_order(bracket_size(input.entrants.len()))
        .into_iter()
        .map(|seed| Slot::of_maybe(by_seed.get(&(seed as i64)).copied()))
        .collect();
    (slots, picked.state)
}

fn eliminate(keys: &mut Keys, slot: &Slot, key: usize) {
    if let Some(entrant) = slot.entrant.as_ref().filter(|_| slot.is_known) {
        keys.insert(entrant.id.clone(), key as i64);
    }
}

fn bracket(id: &str, rounds: Vec<Vec<Match>>) -> Stage {
    Stage {
        id: id.to_string(),
        kind: StageKind::Bracket,
        rounds,
        table: None,
    }
}

fn outcome(stages: Vec<Stage>, keys: Keys, input: &Input<'_>, layout: LayoutState) -> Outcome {
    let is_over = stages
        .iter()
        .flat_map(Stage::matches)
        .all(Match::is_settled);
    Outcome {
        order: order_by(input.entrants, &keys).filter(|_| is_over),
        stages,
        keys,
        layout,
    }
}

pub fn single_elimination(
    play: &mut Play<'_>,
    input: &Input<'_>,
    final_best_of: Option<i64>,
    has_third_place: bool,
) -> Outcome {
    let mut keys = Keys::new();
    let (slots, layout) = first_slots(input);
    let main = play_bracket(play, input, slots, final_best_of);
    let total = main.rounds.len();
    // Doubled, to leave room for the third place between two rounds.
    for (at, lost) in main.losers.iter().enumerate() {
        for slot in lost {
            eliminate(&mut keys, slot, 2 * (at + 1));
        }
    }
    eliminate(&mut keys, &main.champion, 2 * (total + 1));
    let mut stages = vec![bracket("W", main.rounds)];

    let semifinals = total.checked_sub(2).map(|at| main.losers[at].as_slice());
    if let Some([one, two]) = semifinals.filter(|_| has_third_place) {
        let third = play.duel(input.at("P3", 1, 0), one, two, input.phase.best_of);
        // Just above the loser, who keeps the place of a semifinalist.
        eliminate(&mut keys, &third.winner, 2 * total - 1);
        stages.push(bracket("P3", vec![vec![third.played]]));
    }
    outcome(stages, keys, input, layout)
}

/// The bracket of those who lost once.
struct Lower {
    rounds: Vec<Vec<Match>>,
    current: Vec<Slot>,
}

impl Lower {
    fn play(
        &mut self,
        play: &mut Play<'_>,
        input: &Input<'_>,
        keys: &mut Keys,
        pairs: Vec<(Slot, Slot)>,
    ) {
        let round = self.rounds.len() + 1;
        let mut matches = Vec::new();
        self.current = Vec::new();
        for (position, (one, two)) in pairs.iter().enumerate() {
            let place = input.at("L", round, position);
            let duel = play.duel(place, one, two, input.phase.best_of);
            matches.push(duel.played);
            eliminate(keys, &duel.loser, round);
            self.current.push(duel.winner);
        }
        self.rounds.push(matches);
    }

    /// Those left, two by two.
    fn pairs(&self) -> Vec<(Slot, Slot)> {
        let (pairs, _) = self.current.as_chunks();
        pairs
            .iter()
            .map(|[one, two]| (one.clone(), two.clone()))
            .collect()
    }
}

pub fn double(
    play: &mut Play<'_>,
    input: &Input<'_>,
    final_best_of: Option<i64>,
    is_final_reset: bool,
) -> Outcome {
    let mut keys = Keys::new();
    let (slots, layout) = first_slots(input);
    let upper = play_bracket(play, input, slots, None);
    let mut lower = Lower {
        rounds: Vec::new(),
        current: upper.losers.first().cloned().unwrap_or_default(),
    };
    // A round between those left, then one with those who fall from above,
    // crossed so that they don't meet again at once.
    let falls = upper.losers.get(1..).unwrap_or_default();
    if !falls.is_empty() {
        let pairs = lower.pairs();
        lower.play(play, input, &mut keys, pairs);
    }
    for (at, falling) in falls.iter().enumerate() {
        let left = std::mem::take(&mut lower.current);
        let pairs = left.into_iter().zip(falling.iter().rev().cloned());
        lower.play(play, input, &mut keys, pairs.collect());
        if at + 1 < falls.len() {
            let pairs = lower.pairs();
            lower.play(play, input, &mut keys, pairs);
        }
    }

    let best_of = final_best_of.unwrap_or(input.phase.best_of);
    let from_below = lower.current.first().cloned().unwrap_or(PENDING);
    let mut last = play.duel(input.at("GF", 1, 0), &upper.champion, &from_below, best_of);
    let mut finals = Vec::new();
    // The one from above had never lost: the first defeat doesn't put them out.
    if is_final_reset && last.played.status == Status::Done && last.played.winner == Some(1) {
        let again = play.duel(input.at("GF", 2, 0), &upper.champion, &from_below, best_of);
        finals.push(vec![std::mem::replace(&mut last, again).played]);
    }
    eliminate(&mut keys, &last.loser, lower.rounds.len() + 1);
    eliminate(&mut keys, &last.winner, lower.rounds.len() + 2);
    finals.push(vec![last.played]);
    let stages = vec![
        bracket("W", upper.rounds),
        bracket("L", lower.rounds),
        bracket("GF", finals),
    ];
    outcome(stages, keys, input, layout)
}
