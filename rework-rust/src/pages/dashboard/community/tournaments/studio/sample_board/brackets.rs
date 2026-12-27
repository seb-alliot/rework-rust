//! The brackets, with one or two chances.
use super::{
    PENDING, Slot,
    drawer::{Drawer, Place},
    rounds::{Rooms, first_slots, in_pairs},
};
use crate::answer::{Entrant, Match, Phase, Stage};

/// A bracket, and the losers of each of its rounds.
pub(super) struct Bracket {
    pub(super) rounds: Vec<Vec<Match>>,
    champion: Slot,
    losers: Vec<Vec<Slot>>,
}

impl Drawer {
    fn bracket(
        &mut self,
        phase: usize,
        slots: Vec<Slot>,
        best_of: i64,
        final_best_of: Option<i64>,
    ) -> Bracket {
        let total = slots.len().ilog2() as usize;
        let mut bracket = Bracket {
            rounds: Vec::new(),
            champion: PENDING,
            losers: Vec::new(),
        };
        let mut current = slots;
        for round in 1..=total {
            let best_of = match final_best_of {
                Some(sets) if round == total => sets,
                _ => best_of,
            };
            let mut matches = Vec::new();
            let mut losers = Vec::new();
            let mut next = Vec::new();
            for (position, (a, b)) in in_pairs(current).enumerate() {
                let place = Place {
                    phase,
                    stage: "W",
                    round,
                    position,
                    best_of,
                };
                let (played, winner, loser) = self.duel(&place, a, b);
                matches.push(played);
                next.push(winner);
                losers.push(loser);
            }
            bracket.rounds.push(matches);
            bracket.losers.push(losers);
            current = next;
        }
        bracket.champion = current.into_iter().next().unwrap_or(PENDING);
        bracket
    }

    pub(super) fn single(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let slots = first_slots(players, picked);
        let mut bracket = self.bracket(index, slots, phase.best_of, phase.final_best_of);
        let total = bracket.rounds.len();
        let mut stages = vec![Stage::bracket("W", bracket.rounds)];
        if phase.third_place
            && total >= 2
            && let Some((one, other)) = in_pairs(bracket.losers.swap_remove(total - 2)).next()
        {
            let place = Place {
                phase: index,
                stage: "P3",
                round: 1,
                position: 0,
                best_of: phase.best_of,
            };
            let (third, ..) = self.duel(&place, one, other);
            stages.push(Stage::bracket("P3", vec![vec![third]]));
        }
        stages
    }

    pub(super) fn double(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let slots = first_slots(players, picked);
        let winners = self.bracket(index, slots, phase.best_of, None);
        let total = winners.losers.len();
        let mut rounds: Vec<Vec<Match>> = Vec::new();
        let mut losers = winners.losers.into_iter();
        let mut current = losers.next().unwrap_or_default();
        if total >= 2 {
            // Between those left, then with the losers of the next round above,
            // crossed so that nobody meets the same opponent at once.
            current = self.losers_round(index, phase, &mut rounds, in_pairs(current));
            for (round, beaten) in (2..=total).zip(losers) {
                let pairs = current.into_iter().zip(beaten.into_iter().rev());
                current = self.losers_round(index, phase, &mut rounds, pairs);
                if round < total {
                    current = self.losers_round(index, phase, &mut rounds, in_pairs(current));
                }
            }
        }
        let place = Place {
            phase: index,
            stage: "GF",
            round: 1,
            position: 0,
            best_of: phase.final_best_of.unwrap_or(phase.best_of),
        };
        let from_below = current.into_iter().next().unwrap_or(PENDING);
        let (last, ..) = self.duel(&place, winners.champion, from_below);
        vec![
            Stage::bracket("W", winners.rounds),
            Stage::bracket("L", rounds),
            Stage::bracket("GF", vec![vec![last]]),
        ]
    }

    fn losers_round(
        &mut self,
        index: usize,
        phase: &Phase,
        rounds: &mut Vec<Vec<Match>>,
        pairs: impl Iterator<Item = (Slot, Slot)>,
    ) -> Vec<Slot> {
        let round = rounds.len() + 1;
        let mut matches = Vec::new();
        let mut next = Vec::new();
        for (position, (a, b)) in pairs.enumerate() {
            let place = Place {
                phase: index,
                stage: "L",
                round,
                position,
                best_of: phase.best_of,
            };
            let (played, winner, _) = self.duel(&place, a, b);
            matches.push(played);
            next.push(winner);
        }
        rounds.push(matches);
        next
    }
}
