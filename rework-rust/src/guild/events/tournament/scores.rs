//! Checking a score sent for a match, as `normalizeScore` of the bot's
//! `tournament/bracket.ts`.
use runique::{prelude::serde_json::Value, translation::Lang};

use super::{
    bracket::{Match, Status},
    seeding::wins_needed,
};
use base::common::web::sent_values::number;

const HIGHEST_SET_SCORE: f64 = 999.0;

/// What is written down for a match.
pub(super) struct Score {
    pub score1: i32,
    pub score2: i32,
    /// The detail of the sets, when the tournament asks for it.
    pub sets: Option<Vec<[i32; 2]>>,
}

fn told(lang: &Lang, key: &str, best_of: u32, need: u32) -> String {
    lang.get(key)
        .replace("{bestOf}", &best_of.to_string())
        .replace("{need}", &need.to_string())
}

/// A whole number from 0 to `highest`, sent as such or as text.
fn whole_number_up_to(value: Option<&Value>, highest: f64) -> Option<i32> {
    number(value)
        .filter(|sent| sent.fract() == 0.0 && (0.0..=highest).contains(sent))
        .map(|sent| sent as i32)
}

/// The score to write down for `played`, or why it is refused. With the
/// detail of the sets, the sets won come from it.
pub(super) fn checked(
    played: &Match,
    sent: &Value,
    set_detail: bool,
    lang: &Lang,
) -> Result<Score, String> {
    let playable = played.player1.is_some()
        && played.player2.is_some()
        && !matches!(played.status, Status::Waiting | Status::Bye);
    if !playable {
        return Err(lang.get("bot.x6_bracket_match_not_playable").into_owned());
    }
    let best_of = played.best_of;
    let need = wins_needed(best_of);
    let refused = |key: &str| told(lang, key, best_of, need);

    let detail = sent
        .get("sets")
        .and_then(Value::as_array)
        .filter(|_| set_detail);
    let (score1, score2, sets) = match detail {
        Some(detail) => {
            let mut sets = Vec::with_capacity(detail.len());
            for set in detail {
                let scores = set.as_array().map(Vec::as_slice).unwrap_or_default();
                let first = whole_number_up_to(scores.first(), HIGHEST_SET_SCORE);
                let second = whole_number_up_to(scores.get(1), HIGHEST_SET_SCORE);
                let (Some(first), Some(second)) = (first, second) else {
                    return Err(refused("bot.x6_bracket_set_integers"));
                };
                if first == second {
                    return Err(refused("bot.x6_bracket_set_tie"));
                }
                sets.push([first, second]);
            }
            if sets.len() > best_of as usize {
                return Err(refused("bot.x6_bracket_too_many_sets"));
            }
            let won = sets.iter().filter(|[first, second]| first > second).count();
            let lost = sets.len() - won;
            (
                i32::try_from(won).ok(),
                i32::try_from(lost).ok(),
                Some(sets),
            )
        }
        None => {
            let highest = f64::from(need);
            (
                whole_number_up_to(sent.get("score1"), highest),
                whole_number_up_to(sent.get("score2"), highest),
                None,
            )
        }
    };

    let need = i32::try_from(need).unwrap_or(i32::MAX);
    match (score1, score2) {
        (Some(score1), Some(score2))
            if score1 <= need && score2 <= need && !(score1 == need && score2 == need) =>
        {
            Ok(Score {
                score1,
                score2,
                sets,
            })
        }
        _ => Err(refused("bot.x6_bracket_invalid_score")),
    }
}
