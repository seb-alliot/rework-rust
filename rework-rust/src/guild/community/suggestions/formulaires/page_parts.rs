//! The forms of `/dashboard/{guild_id}/suggestions`, under the names the bot reads. It
//! writes them (`/suggestions/config`, `/suggestions/{id}/resolve`) and holds the limits.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{
    field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
};

const CHANNEL: &str = "channelId";
const CATEGORIES: &str = "categories";
const ROLES: &str = "allowedRoleIds";
/// The roles as the page showed them.
const ROLES_SHOWN: &str = "roles_shown";
const THRESHOLD: &str = "voteThreshold";
const NUMBERS: [&str; 5] = [
    "rewardXp",
    "rewardCoins",
    "cooldownMinutes",
    "minAccountAgeDays",
    "minMemberDays",
];
const TOGGLES: [&str; 7] = [
    "createThread",
    "requireComment",
    "voteWhileApproved",
    "notifyAuthor",
    "showVoters",
    "votersForModerators",
    "pinAtThreshold",
];

/// Where the suggestions go, who sends them and how they are decided.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SuggestionSettings {
    pub form: Forms,
}

/// What the staff makes of a suggestion.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SuggestionDecision {
    pub form: Forms,
}

/// The roles in an order of their own: picked again, they are no change.
pub fn roles_shown(ids: &[String]) -> String {
    let mut ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    ids.sort_unstable();
    ids.join(" ")
}

impl SuggestionSettings {
    pub const NAME: &'static str = "suggestion_settings";

    pub fn settings(&self) -> Map<String, Value> {
        let form = &self.form;
        let mut settings = numbers_sent(form, &NUMBERS);
        settings.extend(toggles_sent(form, &TOGGLES));
        settings.insert(CHANNEL.to_string(), id_sent(form, CHANNEL));
        settings.insert(CATEGORIES.to_string(), json!(ids_sent(form, CATEGORIES)));
        // Turned off, the threshold isn't sent.
        let threshold = numbers_sent(form, &[THRESHOLD]).remove(THRESHOLD);
        settings.insert(THRESHOLD.to_string(), threshold.unwrap_or(Value::Null));
        // Left as they were, the roles aren't sent: one deleted since on Discord would
        // have everything refused.
        let roles = ids_sent(form, ROLES);
        if roles_shown(&roles) != field_text(form, ROLES_SHOWN) {
            settings.insert(ROLES.to_string(), json!(roles));
        }
        settings
    }
}

impl SuggestionDecision {
    pub const NAME: &'static str = "suggestion_decision";

    pub fn body(&self) -> Value {
        json!({
            "status": field_text(&self.form, "status"),
            "responseText": id_sent(&self.form, "responseText"),
        })
    }
}

impl FormAccess for SuggestionSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in [CHANNEL, ROLES_SHOWN] {
            form.field(&TextField::plaintext(name));
        }
        for name in NUMBERS.into_iter().chain([THRESHOLD]) {
            form.field(&NumericField::float(name));
        }
        for name in TOGGLES {
            toggle(form, name);
        }
        for name in [CATEGORIES, ROLES] {
            several_ids(form, name);
        }
    }
}

impl FormAccess for SuggestionDecision {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["status", "responseText"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for SuggestionSettings {}
impl RuniqueForm for SuggestionDecision {}
