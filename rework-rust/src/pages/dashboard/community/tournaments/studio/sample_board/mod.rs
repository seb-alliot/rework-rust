//! The board of a format before any result, for the preview of the studio: who
//! meets whom in the first round, and the places waiting after it. The board of
//! a real tournament comes from the bot, which alone reads the results.
mod brackets;
mod drawer;
mod groups_and_lobbies;
mod rounds;

use super::{
    super::answer::{
        Entrant, LayoutState, Match, MatchStatus, Phase, PhaseView, Stage, StageKind, TableRow,
    },
    phases::Flow,
};
use drawer::Drawer;
use rounds::rounds_of;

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
