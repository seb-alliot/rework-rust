//! The phases as the bot will read them, the formats ready to use, and where the
//! players of each phase go. These follow `packages/shared/src/tournaments`,
//! which still has the last word: the bot reads again whatever is saved.
mod flow;
mod formats;
mod limits;

use super::super::answer::{Phase, PhaseKind, Source};
use limits::USUAL_POINTS;

pub use flow::{Cell, Flow, Schema, Slice};
pub use formats::Format;
pub use limits::{Trouble, has_lobby_too_big_for_votes, troubles, within_limits};

pub const BEST_OF: [i64; 4] = [1, 3, 5, 7];

pub const MOST_PHASES: usize = 8;

pub const MOST_ENTRANTS: i64 = 256;

pub const LONGEST_PHASE_NAME: usize = 60;

/// Beyond, the preview can't be read at a glance.
pub const MOST_SAMPLES: i64 = 64;

/// A vote has a button for each player of the lobby.
pub const MOST_VOTE_CHOICES: i64 = 20;

impl Default for Source {
    fn default() -> Self {
        Self {
            phase: None,
            first: 1,
            last: MOST_ENTRANTS,
        }
    }
}

impl Default for Phase {
    fn default() -> Self {
        Self {
            kind: PhaseKind::Single,
            name: String::new(),
            best_of: 1,
            final_best_of: None,
            source: Source::default(),
            third_place: false,
            grand_final_reset: false,
            group_count: 2,
            legs: 1,
            rounds: 0,
            lobby_size: 16,
            keep: 4,
            games: 3,
            points: USUAL_POINTS.to_vec(),
            layout: None,
        }
    }
}

// ── The formats ready to use ────────────────────────────────────────────────

// ── Where the players go ────────────────────────────────────────────────────

// ── What falls badly ────────────────────────────────────────────────────────

/// Two at least.
pub fn next_power_of_two(count: i64) -> i64 {
    (count.max(2) as u64).next_power_of_two() as i64
}

// ── The schema ──────────────────────────────────────────────────────────────
