//! The wins and the sets of each player.
use std::cmp::Ordering;

use runique::prelude::{HashMap, Serialize};

use super::{Entrant, Kind, Match, SharedText, Status};

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub played: i64,
    /// Or the first places, in lobbies.
    pub wins: i64,
    pub losses: i64,
    pub sets_won: i64,
    pub sets_lost: i64,
}

impl Tally {
    fn add(&mut self, won: bool, sets: i64, against: i64) {
        self.played += 1;
        self.sets_won += sets;
        self.sets_lost += against;
        if won {
            self.wins += 1;
        } else {
            self.losses += 1;
        }
    }
}

pub type Tallies = HashMap<SharedText, Tally>;

/// The duels that are over, free passes left out. One settled by forfeit
/// counts without a set.
pub fn duels<'a>(matches: impl Iterator<Item = &'a Match>) -> Tallies {
    let mut tallies = Tallies::new();
    for duel in matches.filter(|one| one.kind == Kind::Duel && one.status == Status::Done) {
        let Some((one, two)) = duel.players() else {
            continue;
        };
        let (sets_one, sets_two) = match duel.scores.as_deref() {
            Some([one, two]) => (*one, *two),
            _ => (0, 0),
        };
        let first_won = duel.winner == Some(0);
        let mut of = |entrant: &Entrant, won: bool, sets: i64, against: i64| {
            let tally = tallies.entry(entrant.id.clone()).or_default();
            tally.add(won, sets, against);
        };
        of(one, first_won, sets_one, sets_two);
        of(two, !first_won, sets_two, sets_one);
    }
    tallies
}

pub fn tally_of_entrant(tallies: &Tallies, entrant: &Entrant) -> Tally {
    tallies.get(&entrant.id).copied().unwrap_or_default()
}

/// The best first: the wins, the difference of sets, the sets won, the seed.
pub fn by_record(tallies: &Tallies, one: &Entrant, two: &Entrant) -> Ordering {
    let rank = |entrant: &Entrant| {
        let tally = tally_of_entrant(tallies, entrant);
        let difference = tally.sets_won - tally.sets_lost;
        (-tally.wins, -difference, -tally.sets_won, entrant.seed)
    };
    Ord::cmp(&rank(one), &rank(two))
}
