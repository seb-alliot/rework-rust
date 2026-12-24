//! `POST /dashboard/{guild_id}/events/control/{event_id}/matches/…`: the score of a
//! match, or that of each of its sets. The tournament says what they may be.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MatchResult {
    pub form: Forms,
}

const FIRST: &str = "score1";
const SECOND: &str = "score2";
const SET: &str = "set_";

impl MatchResult {
    pub const NAME: &'static str = "match_result";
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

    fn score(&self, name: &str) -> i64 {
        self.cleaned::<i64>(name).unwrap_or(0)
    }
}

impl FormAccess for MatchResult {
    impl_form_access!();

    // Drawn by the page, which asks for one or the other.
    fn register_fields(form: &mut Forms) {
        for name in [FIRST, SECOND] {
            form.field(&NumericField::integer(name).min_i64(0, ""));
        }
    }
}

impl RuniqueForm for MatchResult {}
