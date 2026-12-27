//! The matches, played as the scores come.
use std::collections::HashMap;

use runique::prelude::{Serialize, serde_json::Value};

use super::{Entrant, Status, Stored};
use crate::tournament::seeding::wins_needed;
use base_writing::sent_values::number;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Match {
    pub stage: String,
    pub round: usize,
    pub position: usize,
    pub number: usize,
    pub best_of: u32,
    pub player1: Option<Entrant>,
    pub player2: Option<Entrant>,
    pub score1: i32,
    pub score2: i32,
    pub sets: Option<Vec<Value>>,
    /// 1 or 2.
    pub winner: Option<u8>,
    pub status: Status,
}

/// A place of the board: a known player, an empty place (a bye) or a winner
/// not known yet.
#[derive(Clone)]
pub(super) struct Slot {
    pub(super) entrant: Option<Entrant>,
    known: bool,
}

pub(super) const EMPTY: Slot = Slot {
    entrant: None,
    known: true,
};

pub(super) const PENDING: Slot = Slot {
    entrant: None,
    known: false,
};

pub(super) fn filled(entrant: &Entrant) -> Slot {
    Slot {
        entrant: Some(entrant.clone()),
        known: true,
    }
}

/// The sets written down that are two whole scores; `None` without any.
fn sets_in(stored: Option<&Value>) -> Option<Vec<Value>> {
    let is_score = |score: &Value| {
        number(Some(score)).is_some_and(|score| score.fract() == 0.0 && score >= 0.0)
    };
    let sets: Vec<Value> = stored?
        .as_array()?
        .iter()
        .filter(|set| {
            set.as_array().is_some_and(|set| {
                set.len() == 2 && set.iter().all(|score| score.is_number() && is_score(score))
            })
        })
        .cloned()
        .collect();
    (!sets.is_empty()).then_some(sets)
}

pub(super) struct Played {
    pub(super) shown: Match,
    pub(super) winner: Slot,
    pub(super) loser: Slot,
}

pub(super) struct Board<'a> {
    number: usize,
    /// By stage, round and position.
    results: HashMap<(&'a str, usize, usize), &'a Stored<'a>>,
    /// The higher the key, the further the player went; missing while still
    /// in the running.
    pub(super) elimination: HashMap<String, f64>,
}

impl<'a> Board<'a> {
    pub(super) fn new(results: &'a [Stored<'a>]) -> Self {
        Self {
            number: 0,
            results: results
                .iter()
                .filter_map(|stored| {
                    let round = usize::try_from(stored.round).ok()?;
                    let position = usize::try_from(stored.position).ok()?;
                    Some(((stored.stage, round, position), stored))
                })
                .collect(),
            elimination: HashMap::new(),
        }
    }

    pub(super) fn play(
        &mut self,
        stage: &str,
        round: usize,
        position: usize,
        first: &Slot,
        second: &Slot,
        best_of: u32,
    ) -> Played {
        self.number += 1;
        let mut shown = Match {
            stage: stage.to_string(),
            round,
            position,
            number: self.number,
            best_of,
            player1: first.entrant.clone(),
            player2: second.entrant.clone(),
            score1: 0,
            score2: 0,
            sets: None,
            winner: None,
            status: Status::Waiting,
        };
        let waiting = |shown: Match| Played {
            shown,
            winner: PENDING,
            loser: PENDING,
        };
        if !first.known || !second.known {
            return waiting(shown);
        }
        let (Some(one), Some(two)) = (&first.entrant, &second.entrant) else {
            shown.status = Status::Bye;
            let winner = if first.entrant.is_some() {
                first
            } else {
                second
            };
            return Played {
                shown,
                winner: winner.clone(),
                loser: EMPTY,
            };
        };

        let stored = self
            .results
            .get(&(stage, round, position))
            .filter(|stored| stored.player1_id == one.id && stored.player2_id == two.id);
        let Some(stored) = stored else {
            shown.status = Status::Ready;
            return waiting(shown);
        };
        shown.score1 = stored.score1;
        shown.score2 = stored.score2;
        shown.sets = sets_in(stored.sets);
        let need = i64::from(wins_needed(best_of));
        let (score1, score2) = (i64::from(stored.score1), i64::from(stored.score2));
        if score1 >= need && score1 > score2 {
            shown.winner = Some(1);
        } else if score2 >= need && score2 > score1 {
            shown.winner = Some(2);
        }
        match shown.winner {
            None => {
                shown.status = Status::Live;
                waiting(shown)
            }
            Some(winner) => {
                shown.status = Status::Done;
                let (winner, loser) = if winner == 1 {
                    (first, second)
                } else {
                    (second, first)
                };
                Played {
                    shown,
                    winner: winner.clone(),
                    loser: loser.clone(),
                }
            }
        }
    }

    pub(super) fn eliminate(&mut self, slot: &Slot, key: f64) {
        if let Some(entrant) = &slot.entrant {
            self.elimination.insert(entrant.id.clone(), key);
        }
    }
}

pub(super) struct Tree {
    pub(super) rounds: Vec<Vec<Match>>,
    pub(super) champion: Slot,
    /// Those who lost each round.
    pub(super) losers: Vec<Vec<Slot>>,
}
