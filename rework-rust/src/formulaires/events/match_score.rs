//! `PUT /api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/matches/{stage}/{round}/{position}`:
//! the score of a match (`guild::events::tournament::report`).
use runique::prelude::*;

use crate::entities::event_tournament_match;

/// What a score may be comes from the draw: the handler judges it and gives it
/// with `add_value`.
#[form(schema = event_tournament_match, fields = [score1, score2, sets])]
pub struct MatchScore;

impl RuniqueForm for MatchScore {}
