//! What the bot answers about the appeals.
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use pages_core::dashboard::shared::forms::form_choices::Choice;

#[derive(Deserialize)]
pub(super) struct List {
    #[serde(default)]
    pub(super) appeals: Vec<Appeal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Appeal {
    pub(super) id: String,
    pub(super) user_id: String,
    pub(super) user_tag: Option<String>,
    pub(super) avatar: Option<String>,
    #[serde(default)]
    pub(super) data: serde_json::Map<String, Value>,
    pub(super) status: String,
    pub(super) ban_reason: Option<String>,
    pub(super) info_request: Option<String>,
    pub(super) info_response: Option<String>,
    pub(super) decided_by_tag: Option<String>,
    pub(super) decision_reason: Option<String>,
    pub(super) decided_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) dm_delivered: bool,
    pub(super) created_at: DateTime<Utc>,
    #[serde(default)]
    pub(super) messages: Option<Vec<Message>>,
    #[serde(default)]
    pub(super) sanctions: Option<Vec<Item>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) author: String,
    pub(super) author_tag: Option<String>,
    pub(super) content: String,
    pub(super) created_at: DateTime<Utc>,
}

/// A sanction contested by the request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Item {
    pub(super) id: String,
    pub(super) sanction_id: Option<String>,
    pub(super) sanction_type: String,
    #[serde(default)]
    pub(super) sanction_reason: String,
    pub(super) sanction_created_at: DateTime<Utc>,
    pub(super) moderator_tag: Option<String>,
    pub(super) member_statement: Option<String>,
    pub(super) outcome: String,
    pub(super) outcome_note: Option<String>,
}

/// `/appeals/{id}`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Detail {
    pub(super) appeal: Appeal,
    #[serde(default)]
    pub(super) sanctions: Vec<PastSanction>,
    #[serde(default)]
    pub(super) previous_appeals: Vec<PreviousAppeal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PastSanction {
    #[serde(rename = "type")]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) reason: String,
    pub(super) created_at: DateTime<Utc>,
    pub(super) moderator_tag: Option<String>,
    pub(super) archived_at: Option<String>,
    #[serde(default = "default_true")]
    pub(super) appealable: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PreviousAppeal {
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub(super) struct ConfigAnswer {
    pub(super) config: Option<Config>,
}

/// `/appeals/config`, with the defaults of `BanAppeals.svelte`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Config {
    #[serde(default)]
    pub(super) enabled: bool,
    pub(super) form_id: Option<String>,
    pub(super) staff_channel_id: Option<String>,
    pub(super) invite_channel_id: Option<String>,
    #[serde(default = "default_thirty")]
    pub(super) cooldown_days: i64,
    pub(super) welcome_text: Option<String>,
    pub(super) accept_message: Option<String>,
    pub(super) deny_message: Option<String>,
    #[serde(default)]
    pub(super) notify_on_ban_dm: bool,
    #[serde(default)]
    pub(super) appeal_verification: bool,
    #[serde(default = "default_true")]
    pub(super) appeal_save_ip: bool,
    #[serde(default = "default_true")]
    pub(super) appeal_save_device: bool,
    pub(super) appeal_verification_level: Option<String>,
    #[serde(default)]
    pub(super) appealable_types: Vec<String>,
    pub(super) max_sanctions_per_appeal: Option<i64>,
    pub(super) appeal_window_days: Option<i64>,
    pub(super) cooldown_by_type: Option<HashMap<String, i64>>,
    pub(super) form_id_by_type: Option<HashMap<String, String>>,
    #[serde(default)]
    pub(super) notify_on_sanction_dm: bool,
    #[serde(default = "default_true")]
    pub(super) exclude_issuing_moderator: bool,
    #[serde(default = "default_true")]
    pub(super) notify_issuing_moderator: bool,
}

fn default_thirty() -> i64 {
    30
}

#[derive(Deserialize)]
pub(super) struct Forms {
    #[serde(default)]
    pub(super) forms: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StaffServer {
    #[serde(default)]
    pub(super) channels: Vec<Choice>,
    pub(super) staff_guild_name: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Blacklist {
    #[serde(default)]
    pub(super) entries: Vec<Barred>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Barred {
    pub(super) user_id: String,
    pub(super) reason: Option<String>,
    pub(super) added_by_tag: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub(super) struct Stats {
    #[serde(default)]
    pub(super) stats: Vec<ModeratorStat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModeratorStat {
    pub(super) moderator_user_id: String,
    pub(super) moderator_tag: Option<String>,
    pub(super) contested: i64,
    pub(super) overturned: i64,
    pub(super) overturn_rate: f64,
}
