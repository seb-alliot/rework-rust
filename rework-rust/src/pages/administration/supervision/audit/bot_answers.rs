//! What the bot answers about the journal.
use runique::prelude::{serde_json::Value, *};

use super::{FAILED, NOTHING, wording};
use crate::layout::figures::{Fact, ZONE};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text,
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Journal {
    pub(super) entries: Vec<Entry>,
    pub(super) next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub(super) action: String,
    pub(super) actor_id: String,
    pub(super) actor_name: Option<String>,
    pub(super) target_type: Option<String>,
    pub(super) target_id: Option<String>,
    pub(super) summary: String,
    pub(super) outcome: String,
    pub(super) metadata: Option<Value>,
    pub(super) ip: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Default, Deserialize)]
pub(super) struct Actions {
    pub(super) actions: Vec<Counted>,
}

#[derive(Deserialize)]
pub(super) struct Counted {
    pub(super) action: String,
    pub(super) count: i64,
}

impl Entry {
    pub(super) fn has_failed(&self) -> bool {
        self.outcome == FAILED
    }

    pub(super) fn facts(&self) -> Vec<Fact> {
        let or_nothing = |value: &Option<String>| value.as_deref().unwrap_or(NOTHING).to_string();
        let outcome = if self.has_failed() {
            "cns_aud_outcome_failed"
        } else {
            "cns_aud_outcome_ok"
        };
        let kind = self.target_type.as_deref().filter(|kind| !kind.is_empty());
        let date = LocalDate::of(&self.created_at, Written::Precise, &ZONE);
        vec![
            Fact::dated("cns_aud_date", date),
            Fact::said("cns_aud_outcome", text(outcome)),
            Fact::said("cns_aud_actor", or_nothing(&self.actor_name)),
            Fact::code("cns_aud_actor_id", self.actor_id.clone()),
            Fact::said(
                "cns_aud_target",
                kind.map_or_else(|| NOTHING.to_string(), wording::target),
            ),
            Fact::code("cns_aud_target_id", or_nothing(&self.target_id)),
            Fact::code("cns_aud_ip", or_nothing(&self.ip)),
            Fact::code("cns_aud_code", self.action.clone()),
        ]
    }
}
