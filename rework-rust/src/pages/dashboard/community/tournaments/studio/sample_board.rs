//! The board of a format before any result, for the preview of the studio: who
//! meets whom in the first round, and the places waiting after it. The board of
//! a real tournament comes from the bot, which alone reads the results.
use super::{
    super::answer::{
        Entrant, Layout, LayoutState, Match, MatchKind, MatchStatus, Phase, PhaseKind, PhaseView,
        Stage, StageKind, TableRow,
    },
    phases::{Flow, next_power_of_two},
};

/// Each round of lobbies puts players out: there are never that many.
const MOST_ROUNDS: i64 = 64;

/// A place of a match: a player, a free pass, or someone not known yet.
#[derive(Clone)]
struct Slot {
    entrant: Option<Entrant>,
    is_known: bool,
}

const EMPTY: Slot = Slot {
    entrant: None,
    is_known: true,
};
const PENDING: Slot = Slot {
    entrant: None,
    is_known: false,
};

impl Slot {
    fn of(entrant: &Entrant) -> Self {
        Self {
            // A place kept for who will qualify is shown, not played.
            is_known: !entrant.placeholder,
            entrant: Some(entrant.clone()),
        }
    }
}

pub struct SampleBoard {
    pub phases: Vec<PhaseView>,
    pub matches: usize,
    /// Of the longest way through the tournament.
    pub rounds: usize,
}

impl SampleBoard {
    pub fn of(phases: &[Phase], entrants: &[Entrant], flow: &Flow) -> Self {
        let mut registered = entrants.to_vec();
        registered.sort_by_key(|entrant| entrant.seed);
        let mut drawer = Drawer { number: 0 };
        let mut views: Vec<PhaseView> = Vec::new();
        let mut depths: Vec<usize> = Vec::new();
        for (index, phase) in phases.iter().enumerate() {
            let node = &flow.phases[index];
            let before = match phase.source.phase {
                None => Some(&registered),
                // Without results, only a phase nobody plays is over.
                Some(from) => Some(&views[from])
                    .filter(|view| view.complete)
                    .map(|view| &view.entrants),
            };
            let players: Vec<Entrant> = match before {
                Some(players) => players
                    .iter()
                    .skip(phase.source.first as usize - 1)
                    .take(node.plays as usize)
                    .zip(1..)
                    .map(|(entrant, seed)| Entrant {
                        seed,
                        ..entrant.clone()
                    })
                    .collect(),
                None => (1..=node.plays).map(kept_place).collect(),
            };
            let known = players.iter().all(|entrant| !entrant.placeholder);
            let is_played = players.len() >= 2;
            let (stages, layout) = if is_played {
                drawer.stages(index, phase, &players)
            } else if phase.layout.is_some() {
                (Vec::new(), LayoutState::Ignored)
            } else {
                (Vec::new(), LayoutState::Auto)
            };
            let earlier = phase.source.phase.map_or(0, |from| depths[from]);
            depths.push(earlier + rounds_of(phase.kind, &stages));
            views.push(PhaseView {
                kind: phase.kind,
                name: phase.name.clone(),
                known,
                complete: known && !is_played,
                entrants: players,
                layout,
                stages,
                flow: node.clone(),
            });
        }
        Self {
            matches: views
                .iter()
                .flat_map(PhaseView::matches)
                .filter(|played| played.status != MatchStatus::Bye)
                .count(),
            rounds: depths.into_iter().max().unwrap_or_default(),
            phases: views,
        }
    }
}

/// Named after its rank among the qualified.
fn kept_place(seed: i64) -> Entrant {
    Entrant {
        seed,
        placeholder: true,
        ..Entrant::default()
    }
}

/// For who goes to the end of the phase.
fn rounds_of(kind: PhaseKind, stages: &[Stage]) -> usize {
    let length = |id: &str| {
        let stage = stages.iter().find(|stage| stage.id == id);
        stage.map_or(0, |stage| stage.rounds.len())
    };
    if kind == PhaseKind::Double {
        return length("W").max(length("L")) + length("GF");
    }
    let lengths = stages.iter().map(|stage| stage.rounds.len());
    lengths.max().unwrap_or_default()
}

/// Numbers the matches, one after the other through the whole tournament.
struct Drawer {
    number: i64,
}

/// The stage a match is in.
struct Place<'a> {
    phase: usize,
    stage: &'a str,
    round: usize,
    position: usize,
    best_of: i64,
}

/// A bracket, and the losers of each of its rounds.
struct Bracket {
    rounds: Vec<Vec<Match>>,
    champion: Slot,
    losers: Vec<Vec<Slot>>,
}

impl Drawer {
    fn open(&mut self, place: &Place, kind: MatchKind, slots: Vec<Option<Entrant>>) -> Match {
        self.number += 1;
        Match {
            phase: place.phase,
            stage: place.stage.to_owned(),
            round: place.round as i64,
            position: place.position as i64,
            number: self.number,
            kind,
            best_of: place.best_of,
            slots,
            scores: None,
            winner: None,
            status: MatchStatus::Waiting,
            forfeit: false,
            schedule: None,
        }
    }

    /// The match, who goes on, and who is out.
    fn duel(&mut self, place: &Place, a: Slot, b: Slot) -> (Match, Slot, Slot) {
        let slots = vec![a.entrant.clone(), b.entrant.clone()];
        let mut played = self.open(place, MatchKind::Duel, slots);
        if !a.is_known || !b.is_known {
            return (played, PENDING, PENDING);
        }
        if a.entrant.is_some() && b.entrant.is_some() {
            played.status = MatchStatus::Ready;
            return (played, PENDING, PENDING);
        }
        played.status = MatchStatus::Bye;
        played.winner = [&a, &b].iter().position(|slot| slot.entrant.is_some());
        let winner = if a.entrant.is_some() { a } else { b };
        (played, winner, EMPTY)
    }

    fn lobby(&mut self, place: &Place, members: &[Entrant]) -> Match {
        let slots = members.iter().cloned().map(Some).collect();
        let mut played = self.open(place, MatchKind::Heat, slots);
        if members.iter().all(|member| !member.placeholder) {
            played.status = MatchStatus::Ready;
        }
        played
    }

    fn stages(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
    ) -> (Vec<Stage>, LayoutState) {
        let smallest = if phase.kind == PhaseKind::Groups {
            2
        } else {
            1
        };
        let (picked, layout) = picked_by_hand(phase, players, smallest);
        let stages = match phase.kind {
            PhaseKind::Single => self.single(index, phase, players, picked),
            PhaseKind::Double => self.double(index, phase, players, picked),
            PhaseKind::Groups => self.groups(index, phase, players, picked),
            PhaseKind::Swiss => self.swiss(index, phase, players, picked),
            PhaseKind::Points => self.points(index, phase, players, picked),
            PhaseKind::Heats => self.heats(index, phase, players, picked),
        };
        (stages, layout)
    }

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
            for (position, pair) in current.chunks_exact(2).enumerate() {
                let place = Place {
                    phase,
                    stage: "W",
                    round,
                    position,
                    best_of,
                };
                let (played, winner, loser) = self.duel(&place, pair[0].clone(), pair[1].clone());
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

    fn single(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let slots = first_slots(players, picked);
        let bracket = self.bracket(index, slots, phase.best_of, phase.final_best_of);
        let total = bracket.rounds.len();
        let mut stages = vec![Stage::bracket("W", bracket.rounds)];
        if phase.third_place && total >= 2 {
            let place = Place {
                phase: index,
                stage: "P3",
                round: 1,
                position: 0,
                best_of: phase.best_of,
            };
            let beaten = &bracket.losers[total - 2];
            let (third, ..) = self.duel(&place, beaten[0].clone(), beaten[1].clone());
            stages.push(Stage::bracket("P3", vec![vec![third]]));
        }
        stages
    }

    fn double(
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
        let mut current = winners.losers[0].clone();
        if total >= 2 {
            // Between those left, then with the losers of the next round above,
            // crossed so that nobody meets the same opponent at once.
            current = self.losers_round(index, phase, &mut rounds, in_pairs(&current));
            for round in 2..=total {
                let arriving = winners.losers[round - 1].iter().rev().cloned();
                let pairs = current.into_iter().zip(arriving).collect();
                current = self.losers_round(index, phase, &mut rounds, pairs);
                if round < total {
                    current = self.losers_round(index, phase, &mut rounds, in_pairs(&current));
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
        pairs: Vec<(Slot, Slot)>,
    ) -> Vec<Slot> {
        let round = rounds.len() + 1;
        let mut matches = Vec::new();
        let mut next = Vec::new();
        for (position, (a, b)) in pairs.into_iter().enumerate() {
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

    fn groups(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let count = (phase.group_count as usize).min((players.len() / 2).max(1));
        let groups = picked
            .map(without_empty_places)
            .unwrap_or_else(|| shared_out(players, count));
        let mut stages = Vec::new();
        for (group, members) in groups.into_iter().enumerate() {
            let id = format!("G{group}");
            let first_leg = everyone_meets(members.len());
            let second_leg: Vec<Vec<_>> = if phase.legs == 2 {
                first_leg
                    .iter()
                    .map(|day| day.iter().map(|(a, b)| (*b, *a)).collect())
                    .collect()
            } else {
                Vec::new()
            };
            let mut rounds = Vec::new();
            for (day, pairs) in first_leg.iter().chain(&second_leg).enumerate() {
                let mut matches = Vec::new();
                for (position, (a, b)) in pairs.iter().enumerate() {
                    let place = Place {
                        phase: index,
                        stage: &id,
                        round: day + 1,
                        position,
                        best_of: phase.best_of,
                    };
                    let (a, b) = (Slot::of(&members[*a]), Slot::of(&members[*b]));
                    matches.push(self.duel(&place, a, b).0);
                }
                rounds.push(matches);
            }
            stages.push(Stage {
                kind: StageKind::Group,
                rounds,
                table: Some(table_of(members, |_| 0)),
                id,
            });
        }
        stages
    }

    fn swiss(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let count = players.len();
        // Enough for a single unbeaten player.
        let enough = next_power_of_two(count as i64).ilog2() as usize;
        let wanted = match phase.rounds {
            0 => enough,
            rounds => rounds as usize,
        };
        let total = wanted.min((count - 1).max(1));
        let slot = |entrant: Option<Entrant>| entrant.map_or(EMPTY, |entrant| Slot::of(&entrant));
        let first: Vec<(Slot, Slot)> = match picked {
            Some(rooms) => rooms
                .into_iter()
                .map(|room| {
                    let mut room = room.into_iter();
                    (slot(room.next().flatten()), slot(room.next().flatten()))
                })
                .collect(),
            // The upper half against the lower one, the last seed left out if odd.
            None => {
                let half = count / 2;
                let mut pairs: Vec<_> = (0..half)
                    .map(|at| (Slot::of(&players[at]), Slot::of(&players[at + half])))
                    .collect();
                if count % 2 == 1 {
                    pairs.push((Slot::of(&players[count - 1]), EMPTY));
                }
                pairs
            }
        };
        let mut rounds = Vec::new();
        for round in 1..=total {
            let pairs = if round == 1 {
                first.clone()
            } else {
                vec![(PENDING, PENDING); count.div_ceil(2)]
            };
            let mut matches = Vec::new();
            for (position, (a, b)) in pairs.into_iter().enumerate() {
                let place = Place {
                    phase: index,
                    stage: "S",
                    round,
                    position,
                    best_of: phase.best_of,
                };
                matches.push(self.duel(&place, a, b).0);
            }
            rounds.push(matches);
        }
        // A free pass is worth a win.
        let passed: Vec<String> = rounds
            .iter()
            .flatten()
            .filter(|played| played.status == MatchStatus::Bye)
            .filter_map(|played| Some(played.slots[played.winner?].as_ref()?.id.clone()))
            .collect();
        let wins = |entrant: &Entrant| i64::from(passed.contains(&entrant.id));
        vec![Stage {
            id: "S".to_owned(),
            kind: StageKind::Swiss,
            rounds,
            table: Some(table_of(players.to_vec(), wins)),
        }]
    }

    fn points(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let lobbies = lobbies_of(phase, players, picked);
        let rounds = (1..=phase.games as usize)
            .map(|round| self.lobbies(index, "P", round, &lobbies))
            .collect();
        vec![Stage {
            id: "P".to_owned(),
            kind: StageKind::Points,
            rounds,
            table: Some(table_of(players.to_vec(), |_| 0)),
        }]
    }

    fn lobbies(
        &mut self,
        phase: usize,
        stage: &str,
        round: usize,
        lobbies: &[Vec<Entrant>],
    ) -> Vec<Match> {
        lobbies
            .iter()
            .enumerate()
            .map(|(position, members)| {
                let place = Place {
                    phase,
                    stage,
                    round,
                    position,
                    best_of: 1,
                };
                self.lobby(&place, members)
            })
            .collect()
    }

    /// The first ones of each lobby go on, until a single lobby holds everyone.
    fn heats(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
        picked: Option<Rooms>,
    ) -> Vec<Stage> {
        let mut lobbies = lobbies_of(phase, players, picked);
        let mut rounds = Vec::new();
        for round in 1..=MOST_ROUNDS {
            let is_last = lobbies.len() == 1;
            let mut matches = Vec::new();
            let mut going_on: Vec<(i64, i64, Entrant)> = Vec::new();
            for (position, members) in lobbies.iter().enumerate() {
                // Alone in a lobby: nothing to play.
                if members.len() == 1 && !is_last {
                    going_on.push((1, members[0].seed, members[0].clone()));
                    continue;
                }
                let place = Place {
                    phase: index,
                    stage: "H",
                    round: round as usize,
                    position,
                    best_of: 1,
                };
                matches.push(self.lobby(&place, members));
                if !is_last {
                    let kept = phase.keep.min(members.len() as i64 - 1);
                    going_on.extend((1..=kept).map(|rank| (rank, i64::MAX, kept_place(0))));
                }
            }
            rounds.push(matches);
            if is_last {
                break;
            }
            going_on.sort_by_key(|(rank, seed, _)| (*rank, *seed));
            let next: Vec<_> = going_on
                .into_iter()
                .zip(1..)
                .map(|((.., entrant), rank)| {
                    if entrant.placeholder {
                        kept_place(rank)
                    } else {
                        entrant
                    }
                })
                .collect();
            lobbies = split(&next, phase.lobby_size);
        }
        vec![Stage {
            id: "H".to_owned(),
            kind: StageKind::Heats,
            rounds,
            table: None,
        }]
    }
}

impl Stage {
    fn bracket(id: &str, rounds: Vec<Vec<Match>>) -> Self {
        Self {
            id: id.to_owned(),
            kind: StageKind::Bracket,
            rounds,
            table: None,
        }
    }
}

type Rooms = Vec<Vec<Option<Entrant>>>;

/// The matches or the lobbies the staff picked, if they hold every player once.
fn picked_by_hand(
    phase: &Phase,
    players: &[Entrant],
    smallest: usize,
) -> (Option<Rooms>, LayoutState) {
    let Some(layout) = &phase.layout else {
        return (None, LayoutState::Auto);
    };
    match rooms_of(layout, players, phase.kind.has_pairs(), smallest) {
        Some(rooms) => (Some(rooms), LayoutState::Manual),
        None => (None, LayoutState::Ignored),
    }
}

fn rooms_of(
    layout: &Layout,
    players: &[Entrant],
    has_pairs: bool,
    smallest: usize,
) -> Option<Rooms> {
    let mut left: Vec<&Entrant> = players
        .iter()
        .filter(|entrant| !entrant.placeholder)
        .collect();
    let mut rooms = Vec::new();
    for room in layout {
        let fits = if has_pairs {
            room.len() == 2 && room.iter().any(Option::is_some)
        } else {
            room.len() >= smallest && room.iter().all(Option::is_some)
        };
        if !fits {
            return None;
        }
        let mut members = Vec::new();
        for id in room {
            members.push(match id {
                None => None,
                Some(id) => {
                    let at = left.iter().position(|entrant| entrant.id == *id)?;
                    Some(left.swap_remove(at).clone())
                }
            });
        }
        rooms.push(members);
    }
    let is_whole = left.is_empty() && players.iter().all(|entrant| !entrant.placeholder);
    is_whole.then_some(rooms)
}

fn without_empty_places(rooms: Rooms) -> Vec<Vec<Entrant>> {
    rooms
        .into_iter()
        .map(|room| room.into_iter().flatten().collect())
        .collect()
}

fn lobbies_of(phase: &Phase, players: &[Entrant], picked: Option<Rooms>) -> Vec<Vec<Entrant>> {
    picked
        .map(without_empty_places)
        .unwrap_or_else(|| split(players, phase.lobby_size))
}

fn split(players: &[Entrant], lobby_size: i64) -> Vec<Vec<Entrant>> {
    shared_out(players, players.len().div_ceil(lobby_size as usize))
}

/// There and back (A B C C B A…), so that the levels are even.
fn shared_out(players: &[Entrant], count: usize) -> Vec<Vec<Entrant>> {
    let mut rooms = vec![Vec::new(); count];
    for (at, player) in players.iter().enumerate() {
        let (lap, index) = (at / count, at % count);
        let index = if lap % 2 == 1 {
            count - 1 - index
        } else {
            index
        };
        rooms[index].push(player.clone());
    }
    rooms
}

/// The first round of a bracket: a power of two of places.
fn first_slots(players: &[Entrant], picked: Option<Rooms>) -> Vec<Slot> {
    let slot = |entrant: Option<&Entrant>| entrant.map_or(EMPTY, Slot::of);
    let mut slots: Vec<Slot> = match &picked {
        Some(rooms) => rooms
            .iter()
            .flatten()
            .map(|entrant| slot(entrant.as_ref()))
            .collect(),
        None => seed_order(next_power_of_two(players.len() as i64) as usize)
            .into_iter()
            .map(|seed| slot(players.get(seed - 1)))
            .collect(),
    };
    let size = next_power_of_two(slots.len() as i64) as usize;
    slots.resize(size, EMPTY);
    slots
}

/// 1-16, 8-9, 4-13…: the best ones meet as late as possible.
fn seed_order(size: usize) -> Vec<usize> {
    let mut order = vec![1];
    while order.len() < size {
        let next = order.len() * 2;
        order = order
            .into_iter()
            .flat_map(|seed| [seed, next + 1 - seed])
            .collect();
    }
    order
}

fn in_pairs(slots: &[Slot]) -> Vec<(Slot, Slot)> {
    slots
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}

/// Every meeting of a group, day by day: the first one stays, the others turn.
fn everyone_meets(count: usize) -> Vec<Vec<(usize, usize)>> {
    let mut seats: Vec<Option<usize>> = (0..count).map(Some).collect();
    if count % 2 == 1 {
        seats.push(None);
    }
    let mut days = Vec::new();
    for _ in 1..seats.len() {
        let half = seats.len() / 2;
        let pairs = (0..half).filter_map(|at| Some((seats[at]?, seats[seats.len() - 1 - at]?)));
        days.push(pairs.collect());
        seats[1..].rotate_right(1);
    }
    days
}

/// The most wins first, then the best seed.
fn table_of(mut players: Vec<Entrant>, wins: impl Fn(&Entrant) -> i64) -> Vec<TableRow> {
    players.sort_by_key(|entrant| (-wins(entrant), entrant.seed));
    players
        .into_iter()
        .zip(1..)
        .map(|(entrant, rank)| TableRow {
            rank,
            played: 0,
            wins: wins(&entrant),
            losses: 0,
            sets_won: 0,
            sets_lost: 0,
            points: 0,
            buchholz: 0,
            entrant,
        })
        .collect()
}
