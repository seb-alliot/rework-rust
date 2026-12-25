//! `POST /dashboard/{guild_id}/events/control/{event_id}/matches/{stage}/{round}/{position}`:
//! the score of a match, or that of each of its sets. What a score may be comes from the
//! draw: `guild::events::tournament::report` judges it, as it does for the JSON route.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use entities_community_life::event_tournament_match;
use form_shared::leave_labels_to_page;

const FIRST: &str = "score1";
const SECOND: &str = "score2";
const SET: &str = "set_";

/// Its sets have a field each, by their number: the column `sets` isn't sent.
#[form(schema = event_tournament_match, fields = [score1, score2])]
pub struct MatchScore;

impl MatchScore {
    pub const NAME: &'static str = "match_score";
    /// Sent when the score is given set by set, even without any.
    const BY_SET: &'static str = "by_set";

    /// The names of the two scores of the set `number`.
    pub fn set(number: usize) -> [String; 2] {
        [
            format!("{SET}{number}_first"),
            format!("{SET}{number}_second"),
        ]
    }

    /// The set whose first score is sent as `name`.
    pub fn number_in(name: &str) -> Option<usize> {
        name.strip_prefix(SET)?.strip_suffix("_first")?.parse().ok()
    }

    /// What was sent, as `guild::events::tournament::report` reads it: `{ sets }`
    /// or `{ score1, score2 }`.
    pub fn body(&self, request: &Page) -> Value {
        let Some(sent) = request.prisme.checked_data() else {
            return Value::Null;
        };
        if !sent.contains_key(Self::BY_SET) {
            return json!({ "score1": self.score(FIRST), "score2": self.score(SECOND) });
        }
        let mut sets: Vec<usize> = sent
            .keys()
            .filter_map(|name| Self::number_in(name))
            .collect();
        sets.sort_unstable();
        let sets = sets
            .into_iter()
            .map(|number| Self::set(number).map(|name| sent.get(&name).cloned()));
        json!({ "sets": sets.collect::<Vec<_>>() })
    }

    fn score(&self, name: &str) -> i32 {
        self.cleaned::<i32>(name).unwrap_or(0)
    }
}

impl RuniqueForm for MatchScore {
    // Drawn by the page, which asks for the scores or for the sets.
    fn customize(form: &mut Forms) {
        for name in [FIRST, SECOND] {
            form.field(&NumericField::integer(name).min_i64(0, ""));
        }
        leave_labels_to_page(form);
    }
}
