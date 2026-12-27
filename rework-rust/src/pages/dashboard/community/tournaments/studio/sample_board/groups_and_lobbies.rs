//! The groups, the Swiss rounds and the lobbies.
use super::{
    EMPTY, PENDING, Slot,
    drawer::{Drawer, Place},
    kept_place,
    rounds::{
        MOST_ROUNDS, Rooms, everyone_meets, lobbies_of, shared_out, split, without_empty_places,
    },
    table_of,
};
use crate::{
    answer::{Entrant, Match, MatchStatus, Phase, Stage, StageKind},
    studio::phases::next_power_of_two,
};

impl Drawer {
    pub(super) fn groups(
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
                    let [a, b] = [a, b].map(|at| Slot::of(members[*at].clone()));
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

    pub(super) fn swiss(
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
        let slot = |entrant: Option<Entrant>| entrant.map_or(EMPTY, Slot::of);
        let mut first: Vec<(Slot, Slot)> = match picked {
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
                let player = |at: usize| Slot::of(players[at].clone());
                let mut pairs: Vec<_> = (0..half)
                    .map(|at| (player(at), player(at + half)))
                    .collect();
                if count % 2 == 1 {
                    pairs.push((player(count - 1), EMPTY));
                }
                pairs
            }
        };
        let mut rounds = Vec::new();
        for round in 1..=total {
            let pairs = if round == 1 {
                std::mem::take(&mut first)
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
        let passed: Vec<&str> = rounds
            .iter()
            .flatten()
            .filter(|played| played.status == MatchStatus::Bye)
            .filter_map(|played| Some(played.slots[played.winner?].as_ref()?.id.as_str()))
            .collect();
        let wins = |entrant: &Entrant| i64::from(passed.contains(&entrant.id.as_str()));
        let table = table_of(players.to_vec(), wins);
        vec![Stage {
            id: "S".to_owned(),
            kind: StageKind::Swiss,
            rounds,
            table: Some(table),
        }]
    }

    pub(super) fn points(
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
    pub(super) fn heats(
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
