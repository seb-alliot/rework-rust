//! The engine of the tournaments, without database nor Discord, as the bot's
//! `tournament/bracket.ts`: from the seeds and the scores written down, it
//! works out the whole board again (who plays which match, who goes on, who
//! is out) and the ranking.
//!
//! A score only counts while the two players written with it are still those
//! of the match: correcting a result upstream makes the following matches
//! void without anything to erase.
use std::{cmp::Ordering, collections::HashMap};

use runique::prelude::{Serialize, serde_json::Value};

use super::seeding::{bracket_size, round_robin, seed_order, serpentine, wins_needed};
use crate::common::sent_values::number;

const FORMATS: [&str; 3] = ["SINGLE", "DOUBLE", "GROUPS"];
const BEST_OF: [u32; 4] = [1, 3, 5, 7];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub format: &'static str,
    pub best_of: u32,
    /// Of the final (the grand final of a double elimination); `None` for
    /// the same as the rest.
    pub final_best_of: Option<u32>,
    /// The score of each set is written, not only the sets won.
    pub set_detail: bool,
    pub third_place: bool,
    /// 1 for players alone; beyond, teams of that size, captain included.
    pub team_size: i32,
    pub group_count: i32,
    /// Qualified from each group for the finals; 0 when the groups are all.
    pub group_qualifiers: i32,
    /// 0 for no limit.
    pub max_entries: i32,
}

/// A whole number within `lowest..=highest`, `usual` for anything else.
fn whole(value: Option<&Value>, lowest: i32, highest: i32, usual: i32) -> i32 {
    match number(value) {
        Some(sent) if sent.fract() == 0.0 => {
            sent.clamp(f64::from(lowest), f64::from(highest)) as i32
        }
        _ => usual,
    }
}

fn best_of(value: Option<&Value>) -> Option<u32> {
    let sent = number(value)?;
    BEST_OF.into_iter().find(|known| f64::from(*known) == sent)
}

/// Reads `Event.config.tournament`, filled by the editor: anything missing or
/// wrong takes its usual value.
pub(super) fn settings_in(config: Option<&Value>) -> Settings {
    let sent = config.and_then(|config| config.get("tournament"));
    let of = |name: &str| sent.and_then(|sent| sent.get(name));
    let is_set = |name: &str| of(name).and_then(Value::as_bool) == Some(true);
    let format = of("format").and_then(Value::as_str);
    Settings {
        format: FORMATS
            .into_iter()
            .find(|known| Some(*known) == format)
            .unwrap_or("SINGLE"),
        best_of: best_of(of("bestOf")).unwrap_or(3),
        final_best_of: best_of(of("finalBestOf")),
        set_detail: is_set("setDetail"),
        third_place: is_set("thirdPlace"),
        team_size: whole(of("teamSize"), 1, 10, 1),
        group_count: whole(of("groupCount"), 1, 16, 2),
        group_qualifiers: whole(of("groupQualifiers"), 0, 8, 2),
        max_entries: whole(of("maxEntries"), 0, 256, 0),
    }
}

#[derive(Clone, Serialize)]
pub(super) struct Entrant {
    pub id: String,
    pub name: String,
    pub seed: i32,
    pub members: Vec<String>,
}

/// A score as the database holds it.
pub(super) struct Stored {
    pub stage: String,
    pub round: i32,
    pub position: i32,
    pub player1_id: String,
    pub player2_id: String,
    pub score1: i32,
    pub score2: i32,
    pub sets: Option<Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Waiting,
    Ready,
    Live,
    Done,
    Bye,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Match {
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

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tally {
    wins: i64,
    losses: i64,
    sets_won: i64,
    sets_lost: i64,
}

#[derive(Serialize)]
pub(super) struct GroupRow {
    entrant: Entrant,
    rank: usize,
    #[serde(flatten)]
    tally: Tally,
}

#[derive(Serialize)]
pub(super) struct Stage {
    /// `W`, `L`, `GF`, `P3`, `PO` or `G0`…`Gn`.
    pub id: String,
    kind: &'static str,
    pub rounds: Vec<Vec<Match>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<Vec<GroupRow>>,
}

#[derive(Serialize)]
pub(super) struct Standing {
    entrant: Entrant,
    /// `None` while still in the running.
    placement: Option<usize>,
    #[serde(flatten)]
    tally: Tally,
}

#[derive(Serialize)]
pub(super) struct Tournament {
    pub settings: Settings,
    pub entrants: Vec<Entrant>,
    pub stages: Vec<Stage>,
    standings: Vec<Standing>,
    champion: Option<Entrant>,
}

/// A place of the board: a known player, an empty place (a bye) or a winner
/// not known yet.
#[derive(Clone)]
struct Slot {
    entrant: Option<Entrant>,
    known: bool,
}

const EMPTY: Slot = Slot {
    entrant: None,
    known: true,
};
const PENDING: Slot = Slot {
    entrant: None,
    known: false,
};

fn filled(entrant: &Entrant) -> Slot {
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

struct Played {
    shown: Match,
    winner: Slot,
    loser: Slot,
}

struct Board<'a> {
    number: usize,
    results: HashMap<String, &'a Stored>,
    /// The higher the key, the further the player went; missing while still
    /// in the running.
    elimination: HashMap<String, f64>,
}

impl<'a> Board<'a> {
    fn new(results: &'a [Stored]) -> Self {
        Self {
            number: 0,
            results: results
                .iter()
                .map(|stored| {
                    let key = format!("{}:{}:{}", stored.stage, stored.round, stored.position);
                    (key, stored)
                })
                .collect(),
            elimination: HashMap::new(),
        }
    }

    fn play(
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
            .get(&format!("{stage}:{round}:{position}"))
            .filter(|stored| stored.player1_id == one.id && stored.player2_id == two.id);
        let Some(stored) = stored else {
            shown.status = Status::Ready;
            return waiting(shown);
        };
        shown.score1 = stored.score1;
        shown.score2 = stored.score2;
        shown.sets = sets_in(stored.sets.as_ref());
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

    fn eliminate(&mut self, slot: &Slot, key: f64) {
        if let Some(entrant) = &slot.entrant {
            self.elimination.insert(entrant.id.clone(), key);
        }
    }
}

struct Tree {
    rounds: Vec<Vec<Match>>,
    champion: Slot,
    /// Those who lost each round.
    losers: Vec<Vec<Slot>>,
}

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
        for (position, pair) in current.chunks_exact(2).enumerate() {
            let played = board.play(stage, round, position, &pair[0], &pair[1], round_best_of);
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
fn knockout(board: &mut Board, stage: &str, slots: Vec<Slot>, settings: &Settings) -> Vec<Stage> {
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

fn bracket_slots(entrants: &[Entrant]) -> Vec<Slot> {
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

fn double_elimination(board: &mut Board, entrants: &[Entrant], settings: &Settings) -> Vec<Stage> {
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
            .chunks_exact(2)
            .map(|pair| (pair[0].clone(), pair[1].clone()))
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

fn tally<'a>(matches: impl Iterator<Item = &'a Match>) -> HashMap<String, Tally> {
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
fn by_record(totals: &HashMap<String, Tally>, first: &Entrant, second: &Entrant) -> Ordering {
    let one = totals.get(&first.id).copied().unwrap_or_default();
    let two = totals.get(&second.id).copied().unwrap_or_default();
    two.wins
        .cmp(&one.wins)
        .then((two.sets_won - two.sets_lost).cmp(&(one.sets_won - one.sets_lost)))
        .then(two.sets_won.cmp(&one.sets_won))
        .then(first.seed.cmp(&second.seed))
}

fn group_stage(board: &mut Board, entrants: &[Entrant], settings: &Settings) -> Vec<Stage> {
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

/// Works the whole tournament out again. `entrants` only holds those who have
/// a seed.
pub(super) fn build(settings: Settings, entrants: Vec<Entrant>, results: &[Stored]) -> Tournament {
    let mut board = Board::new(results);
    let stages = if entrants.len() < 2 {
        Vec::new()
    } else {
        match settings.format {
            "DOUBLE" => double_elimination(&mut board, &entrants, &settings),
            "GROUPS" => group_stage(&mut board, &entrants, &settings),
            _ => knockout(&mut board, "W", bracket_slots(&entrants), &settings),
        }
    };

    let totals = tally(
        stages
            .iter()
            .flat_map(|stage| stage.rounds.iter().flatten()),
    );
    let keys = &board.elimination;
    // The place is 1 plus those who went further, counting those still in the
    // running: they will end ahead.
    let placement = |entrant: &Entrant| -> Option<usize> {
        let key = *keys.get(&entrant.id)?;
        let ahead = entrants
            .iter()
            .filter(|other| keys.get(&other.id).is_none_or(|other| *other > key))
            .count();
        Some(1 + ahead)
    };
    let mut standings: Vec<Standing> = entrants
        .iter()
        .map(|entrant| Standing {
            entrant: entrant.clone(),
            placement: placement(entrant),
            tally: totals.get(&entrant.id).copied().unwrap_or_default(),
        })
        .collect();
    standings.sort_by(|first, second| {
        first
            .placement
            .unwrap_or(0)
            .cmp(&second.placement.unwrap_or(0))
            .then_with(|| by_record(&totals, &first.entrant, &second.entrant))
    });

    let mut leaders = standings.iter().filter(|row| row.placement == Some(1));
    let champion = match (leaders.next(), leaders.next()) {
        (Some(leader), None) => Some(leader.entrant.clone()),
        _ => None,
    };
    Tournament {
        settings,
        entrants,
        stages,
        standings,
        champion,
    }
}

pub(super) fn find_match<'a>(
    tournament: &'a Tournament,
    stage: &str,
    round: usize,
    position: usize,
) -> Option<&'a Match> {
    tournament
        .stages
        .iter()
        .find(|shown| shown.id == stage)?
        .rounds
        .get(round.checked_sub(1)?)?
        .iter()
        .find(|played| played.position == position)
}
