//! What a phase may hold, and what goes wrong in a format.
use super::{
    BEST_OF, LONGEST_PHASE_NAME, MOST_ENTRANTS, MOST_VOTE_CHOICES, flow::Flow, next_power_of_two,
};
use crate::answer::{Phase, PhaseKind, Source};

pub(super) const USUAL_POINTS: [i64; 7] = [10, 7, 5, 4, 3, 2, 1];

const MOST_POINT_PLACES: usize = 100;

const MOST_POINTS: i64 = 10_000;

/// The most players of a new slice.
pub(super) const LARGEST_SLICE: i64 = 8;

pub(super) const USUAL_SLICE: i64 = 4;

impl Phase {
    /// Within the limits of the bot. `index`: its place among the phases.
    fn within_limits(&self, index: usize) -> Self {
        let source = &self.source;
        let first = source.first.clamp(1, MOST_ENTRANTS - 1);
        let lobby_size = self.lobby_size.clamp(2, 100);
        let points: Vec<_> = self
            .points
            .iter()
            .copied()
            .filter(|points| (0..=MOST_POINTS).contains(points))
            .take(MOST_POINT_PLACES)
            .collect();
        Self {
            kind: self.kind,
            name: self.name.trim().chars().take(LONGEST_PHASE_NAME).collect(),
            best_of: if self.kind.has_lobbies() || !BEST_OF.contains(&self.best_of) {
                1
            } else {
                self.best_of
            },
            final_best_of: self.final_best_of.filter(|sets| BEST_OF.contains(sets)),
            source: Source {
                // Always a phase before it: they never loop.
                phase: source
                    .phase
                    .and_then(|phase| Some(phase.min(index.checked_sub(1)?))),
                first,
                last: source.last.clamp(first + 1, MOST_ENTRANTS),
            },
            third_place: self.third_place,
            grand_final_reset: self.grand_final_reset,
            group_count: self.group_count.clamp(1, 32),
            legs: self.legs.clamp(1, 2),
            rounds: self.rounds.clamp(0, 15),
            lobby_size,
            keep: self.keep.clamp(1, lobby_size - 1),
            games: self.games.clamp(1, 20),
            points: if points.is_empty() {
                USUAL_POINTS.to_vec()
            } else {
                points
            },
            layout: self.layout.clone(),
        }
    }
}

pub fn within_limits<'a>(phases: impl Iterator<Item = &'a Phase>) -> Vec<Phase> {
    phases
        .enumerate()
        .map(|(index, phase)| phase.within_limits(index))
        .collect()
}

pub fn has_lobby_too_big_for_votes(phases: &[Phase]) -> bool {
    phases
        .iter()
        .any(|phase| phase.kind.has_lobbies() && phase.lobby_size > MOST_VOTE_CHOICES)
}

pub enum Trouble {
    Empty,
    /// The qualified don't share out between the groups.
    UnevenGroups {
        count: i64,
        groups: i64,
        last: i64,
    },
    /// The bracket starts with free passes.
    Byes {
        count: i64,
        byes: i64,
        last: i64,
    },
}

/// One at most for each phase, with the last place that solves it. The entrants
/// are what they are: only the slices of another phase are corrected.
pub fn troubles(phases: &[Phase], flow: &Flow) -> Vec<(usize, Trouble)> {
    phases
        .iter()
        .enumerate()
        .filter_map(|(index, phase)| Some((index, trouble(phases, flow, index, phase)?)))
        .collect()
}

fn trouble(phases: &[Phase], flow: &Flow, index: usize, phase: &Phase) -> Option<Trouble> {
    let count = flow.phases[index].plays;
    if count < 2 {
        return Some(Trouble::Empty);
    }
    let from = phase.source.phase?;
    let first = phase.source.first;
    let available = flow.phases[from].plays;
    let parent = &phases[from];
    if parent.kind == PhaseKind::Groups && first == 1 {
        let groups = parent.group_count.min((available / 2).max(1));
        if count % groups != 0 {
            let up = (count / groups + 1) * groups;
            let last = if up <= available { up } else { up - groups };
            return Some(Trouble::UnevenGroups {
                count,
                groups,
                last,
            });
        }
    }
    let up = next_power_of_two(count);
    if !phase.kind.is_bracket() || count <= 2 || up == count {
        return None;
    }
    let size = if first - 1 + up <= available {
        up
    } else {
        up / 2
    };
    Some(Trouble::Byes {
        count,
        byes: up - count,
        last: first - 1 + size,
    })
}
