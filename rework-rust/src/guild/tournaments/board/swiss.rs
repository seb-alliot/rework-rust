//! Swiss rounds: nobody is put out, and each round opposes players with close
//! records.
use runique::prelude::{HashMap, HashSet};

use super::{
    Entrant, Match, Row, Stage, StageKind, Status,
    play::{EMPTY, Input, Keys, Outcome, PENDING, Play, Slot, picked_pairs},
    tally::{self, Tallies},
};

const STAGE: &str = "S";
/// Beyond that many tries, players meet again rather than search for long.
const MOST_TRIES: usize = 20_000;

type Pairs = Vec<(Slot, Slot)>;

/// As many rounds as it takes for one player at most to stay unbeaten, and
/// one less than the players at most.
fn round_count(rounds: i64, players: usize) -> usize {
    let most = Ord::max(1, players.saturating_sub(1));
    let wanted = match usize::try_from(rounds) {
        Ok(rounds) if rounds > 0 => rounds,
        _ => Ord::max(2, players).next_power_of_two().ilog2() as usize,
    };
    Ord::min(most, wanted)
}

/// The upper half against the lower one; the last seed passes when they are
/// odd.
fn first_round(entrants: &[Entrant]) -> Pairs {
    let half = entrants.len() / 2;
    let (upper, rest) = entrants.split_at(half);
    let mut pairs: Pairs = upper
        .iter()
        .zip(rest)
        .map(|(one, two)| (Slot::of(one), Slot::of(two)))
        .collect();
    if let Some(alone) = rest.get(half) {
        pairs.push((Slot::of(alone), EMPTY));
    }
    pairs
}

fn pair_key(one: &str, two: &str) -> (String, String) {
    if one < two {
        (one.to_string(), two.to_string())
    } else {
        (two.to_string(), one.to_string())
    }
}

/// The search of pairs who never met, in the order of the ranking.
struct Pairing<'a> {
    order: &'a [Entrant],
    met: &'a HashSet<(String, String)>,
    tries: usize,
    is_taken: Vec<bool>,
    pairs: Vec<(usize, usize)>,
}

impl Pairing<'_> {
    fn solve(&mut self) -> bool {
        let Some(one) = self.is_taken.iter().position(|is_taken| !is_taken) else {
            return true;
        };
        self.is_taken[one] = true;
        for two in one + 1..self.order.len() {
            if self.tries == 0 {
                break;
            }
            let key = pair_key(&self.order[one].id, &self.order[two].id);
            if self.is_taken[two] || self.met.contains(&key) {
                continue;
            }
            self.tries -= 1;
            self.is_taken[two] = true;
            self.pairs.push((one, two));
            if self.solve() {
                return true;
            }
            self.is_taken[two] = false;
            self.pairs.pop();
        }
        self.is_taken[one] = false;
        false
    }
}

/// The wins, a free pass being one, and who had one.
fn totals<'a>(matches: impl Iterator<Item = &'a Match> + Clone) -> (Tallies, HashSet<String>) {
    let mut totals = tally::duels(matches.clone());
    let mut passed = HashSet::new();
    for pass in matches.filter(|one| one.status == Status::Bye) {
        let winner = pass.winner.and_then(|at| pass.slots.get(at));
        if let Some(entrant) = winner.and_then(Option::as_ref) {
            totals.entry(entrant.id.clone()).or_default().wins += 1;
            passed.insert(entrant.id.clone());
        }
    }
    (totals, passed)
}

fn next_round(entrants: &[Entrant], earlier: &[Vec<Match>]) -> Pairs {
    let earlier = earlier.iter().flatten();
    let (totals, passed) = totals(earlier.clone());
    let met: HashSet<(String, String)> = earlier
        .filter(|one| one.status == Status::Done)
        .filter_map(Match::players)
        .map(|(one, two)| pair_key(&one.id, &two.id))
        .collect();
    let mut order = entrants.to_vec();
    order.sort_by_key(|entrant| {
        (
            -tally::tally_of_entrant(&totals, entrant).wins,
            entrant.seed,
        )
    });

    let mut alone = None;
    if order.len() % 2 == 1 {
        // The lowest who never had a free pass, the first when all had one.
        let lowest = order
            .iter()
            .rposition(|entrant| !passed.contains(&entrant.id));
        alone = Some(order.remove(lowest.unwrap_or(0)));
    }
    let mut pairing = Pairing {
        order: &order,
        met: &met,
        tries: MOST_TRIES,
        is_taken: vec![false; order.len()],
        pairs: Vec::new(),
    };
    let pairs = if pairing.solve() {
        pairing.pairs
    } else {
        (0..order.len() / 2)
            .map(|at| (2 * at, 2 * at + 1))
            .collect()
    };
    let mut pairs: Pairs = pairs
        .into_iter()
        .map(|(one, two)| (Slot::of(&order[one]), Slot::of(&order[two])))
        .collect();
    pairs.extend(alone.map(|alone| (Slot::of(&alone), EMPTY)));
    pairs
}

/// The wins of the opponents each one met.
fn opponents_wins(rounds: &[Vec<Match>], totals: &Tallies) -> HashMap<String, i64> {
    let mut wins: HashMap<String, i64> = HashMap::new();
    let done = rounds.iter().flatten();
    for (one, two) in done
        .filter(|one| one.status == Status::Done)
        .filter_map(Match::players)
    {
        *wins.entry(one.id.clone()).or_default() += tally::tally_of_entrant(totals, two).wins;
        *wins.entry(two.id.clone()).or_default() += tally::tally_of_entrant(totals, one).wins;
    }
    wins
}

pub fn play(play: &mut Play<'_>, input: &Input<'_>, rounds: i64) -> Outcome {
    let entrants = input.entrants;
    let is_known = entrants.iter().all(|entrant| !entrant.placeholder);
    let picked = picked_pairs(input);
    let count = round_count(rounds, entrants.len());
    let mut rounds: Vec<Vec<Match>> = Vec::new();
    for round in 1..=count {
        let pairs = if round == 1 {
            match &picked.rooms {
                Some(rooms) => rooms
                    .iter()
                    .map(|room| {
                        let slot =
                            |at: usize| Slot::of_maybe(room.get(at).and_then(Option::as_ref));
                        (slot(0), slot(1))
                    })
                    .collect(),
                None => first_round(entrants),
            }
        } else if is_known && rounds.iter().flatten().all(Match::is_settled) {
            next_round(entrants, &rounds)
        } else {
            vec![(PENDING, PENDING); entrants.len().div_ceil(2)]
        };
        let mut matches = Vec::new();
        for (position, (one, two)) in pairs.iter().enumerate() {
            let place = input.at(STAGE, round, position);
            let duel = play.duel(place, one, two, input.phase.best_of);
            matches.push(duel.played);
        }
        rounds.push(matches);
    }

    let (totals, _) = totals(rounds.iter().flatten());
    let against = opponents_wins(&rounds, &totals);
    let buchholz = |entrant: &Entrant| against.get(&entrant.id).copied().unwrap_or(0);
    let mut order = entrants.to_vec();
    order.sort_by_key(|entrant| {
        let tally = tally::tally_of_entrant(&totals, entrant);
        (
            -tally.wins,
            -buchholz(entrant),
            tally.sets_lost - tally.sets_won,
            -tally.sets_won,
            entrant.seed,
        )
    });
    let table = order
        .iter()
        .enumerate()
        .map(|(at, entrant)| Row {
            entrant: entrant.clone(),
            rank: at + 1,
            tally: tally::tally_of_entrant(&totals, entrant),
            points: 0,
            buchholz: buchholz(entrant),
        })
        .collect();

    let is_over = is_known && rounds.iter().flatten().all(Match::is_settled);
    let keys: Keys = order
        .iter()
        .enumerate()
        .filter(|_| is_over)
        .map(|(at, entrant)| (entrant.id.clone(), -(at as i64)))
        .collect();
    let stage = Stage {
        id: STAGE.to_string(),
        kind: StageKind::Swiss,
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
