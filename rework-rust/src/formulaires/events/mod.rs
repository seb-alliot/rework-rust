//! The events: `/dashboard/{guild_id}/events`.
mod match_score;
mod new_event;

pub use match_score::MatchScore;
pub use new_event::NewEvent;
