//! The result the page sends for a match, checked.
use runique::prelude::{serde_json::Value, *};

use super::{are_places, refused};
use crate::board::{Kind, Match, Status};
use base_web::response::Failure;

/// The result sent. In a duel, the winner has just the sets it takes; in a lobby, each
/// has their own place.
pub fn scores_in(found: &Match, sent: &Value) -> Result<Vec<i32>, Failure> {
    if !matches!(found.status, Status::Ready | Status::Done) {
        let status = StatusCode::CONFLICT;
        return Err(refused(status, "tournament_match_not_playable"));
    }
    let whole = |name: &str| -> Option<Vec<i64>> {
        let list = sent.get(name)?.as_array()?;
        let whole = |value: &Value| {
            let number = value.as_f64().filter(|number| number.fract() == 0.0)?;
            Some(number as i64)
        };
        list.iter().map(whole).collect()
    };
    let (scores, code) = if found.kind == Kind::Heat {
        let places = whole("places");
        let places = places.filter(|places| are_places(places, found.slots.len()));
        (places, "tournament_invalid_places")
    } else {
        let need = found.best_of / 2 + 1;
        let is_won = |scores: &Vec<i64>| {
            let [one, two] = scores.as_slice() else {
                return false;
            };
            let (most, least) = (Ord::max(*one, *two), Ord::min(*one, *two));
            most == need && (0..need).contains(&least)
        };
        (whole("scores").filter(is_won), "tournament_invalid_score")
    };
    let scores = scores.ok_or_else(|| refused(StatusCode::BAD_REQUEST, code))?;
    // Within a hundred places or a few sets.
    Ok(scores.into_iter().map(|score| score as i32).collect())
}
