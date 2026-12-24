//! The form of the studio of a tournament, under the names of
//! `guild::tournaments::drafts` and of the bot, which hold its limits.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};

use super::sheet_parts::time_in;
use crate::formulaires::shared::settings_parts::{
    id_sent, ids_sent, numbers_sent, several_ids, written,
};

const CHANNEL: &str = "channelId";
const PLACES: &str = "maxEntrants";
const SCHEDULED_AT: &str = "scheduledAt";
const PHASES: &str = "phases";
const REQUIRED_ROLES: &str = "requiredRoleIds";
const RESULT_ROLES: &str = "resultRoleIds";
const TEAM_SIZE: &str = "teamSize";
const VOTE_MINUTES: &str = "voteMinutes";
const NUMBERS: [&str; 4] = [PLACES, TEAM_SIZE, VOTE_MINUTES, "votesAtOnce"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct StudioDetails {
    pub form: Forms,
}

impl StudioDetails {
    pub const NAME: &'static str = "tournament_studio";

    pub fn scheduled_at(&self) -> Option<NaiveDateTime> {
        time_in(&self.form, SCHEDULED_AT)
    }

    /// `sent`: every field that came. Those the page locked didn't, and stay as they
    /// were.
    pub fn body(&self, sent: &StrMap, scheduled_at: Option<DateTime<Utc>>) -> Value {
        let form = &self.form;
        let mut body = Map::new();
        for name in ["title", "description"] {
            body.insert(name.to_string(), json!(written(form, name)));
        }
        body.insert(
            RESULT_ROLES.to_string(),
            json!(ids_sent(form, RESULT_ROLES)),
        );
        if let Ok(phases) = serde_json::from_str::<Value>(written(form, PHASES)) {
            body.insert(PHASES.to_string(), phases);
        }
        if sent.contains_key(CHANNEL) {
            body.insert(CHANNEL.to_string(), id_sent(form, CHANNEL));
        }
        // Always there until it starts: an empty list of roles isn't sent at all.
        if sent.contains_key(PLACES) {
            body.insert(SCHEDULED_AT.to_string(), json!(scheduled_at));
            let roles = ids_sent(form, REQUIRED_ROLES);
            body.insert(REQUIRED_ROLES.to_string(), json!(roles));
            // Each plays alone and the staff enters the results, unless said below.
            body.insert(TEAM_SIZE.to_string(), json!(1));
            body.insert(VOTE_MINUTES.to_string(), json!(0));
        }
        body.extend(numbers_sent(form, &NUMBERS));
        Value::Object(body)
    }
}

impl FormAccess for StudioDetails {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in ["title", "description", CHANNEL, SCHEDULED_AT, PHASES] {
            form.field(&TextField::plaintext(name));
        }
        for name in NUMBERS {
            form.field(&NumericField::float(name));
        }
        for name in [REQUIRED_ROLES, RESULT_ROLES] {
            several_ids(form, name);
        }
    }
}

impl RuniqueForm for StudioDetails {}
