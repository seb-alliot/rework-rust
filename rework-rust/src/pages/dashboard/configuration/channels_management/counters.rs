//! The voice channels whose name holds a figure of the server.
use runique::prelude::serde_json::{self, Map, Value, json};
use runique::prelude::*;

use super::answer;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::{text, text_with},
};

const COUNT: &str = "{count}";
const GOAL: &str = "{goal}";

/// Their key, the texts of their label and of an example of name, their usual
/// name.
const COUNTERS: [(&str, &str, &str, &str); 6] = [
    (
        "member",
        "cm_member_counter_label",
        "cm_template_members_placeholder",
        "👤 Members: {count}",
    ),
    (
        "bot",
        "cm_bot_counter_label",
        "cm_template_bots_placeholder",
        "🤖 Bots: {count}",
    ),
    (
        "role",
        "cm_role_counter_label",
        "cm_template_staff_placeholder",
        "👑 Staff: {count}",
    ),
    (
        "channel",
        "cm_channel_counter_label",
        "cm_template_channels_placeholder",
        "💬 Channels: {count}",
    ),
    (
        "category",
        "cm_category_counter_label",
        "cm_template_categories_placeholder",
        "📁 Categories: {count}",
    ),
    (
        "activity",
        "cm_activity_counter_label",
        "cm_template_activity_placeholder",
        "📈 Active 24h: {count}",
    ),
];

/// What a counter of the server's own counts.
const KINDS: [(&str, &str); 10] = [
    ("members", "cm_opt_members_total"),
    ("bots", "cm_opt_bots_total"),
    ("online", "cm_opt_members_online"),
    ("voice", "cm_opt_members_voice"),
    ("role", "cm_opt_specific_role"),
    ("channels", "cm_opt_channels_total"),
    ("categories", "cm_opt_categories_total"),
    ("activity", "cm_opt_activity_24h"),
    ("boosts", "cm_opt_server_boosts"),
    ("goal", "cm_opt_member_goal"),
];

#[derive(Serialize)]
pub struct Counters {
    is_on: bool,
    category_id: Option<String>,
    categories: Vec<Choice>,
    voices: Vec<Choice>,
    roles: Vec<Choice>,
    counters: Vec<Counter>,
    own: Vec<OwnCounter>,
    /// What one the member adds starts with.
    new: OwnCounter,
    /// What the page sends besides its fields, or it would be lost.
    kept: String,
    count_hint: String,
    goal_hint: String,
    name_example: String,
    goal_example: String,
}

#[derive(Serialize)]
struct Counter {
    /// The names of its fields start with it.
    key: &'static str,
    label: String,
    is_on: bool,
    channel_id: Option<String>,
    template: String,
    example: String,
    /// Only for the one of a role.
    counts_role: bool,
    role_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct OwnCounter {
    enabled: bool,
    #[serde(rename(deserialize = "type"))]
    kind: String,
    channel_id: Option<String>,
    /// Set by a command of the bot, not by the page.
    channel_type: Option<String>,
    template: String,
    role_target_id: Option<String>,
    goal_target: Option<i64>,
    #[serde(skip_deserializing)]
    kinds: Vec<SelectOption>,
}

impl Default for OwnCounter {
    fn default() -> Self {
        Self {
            enabled: true,
            kind: "members".to_string(),
            channel_id: None,
            channel_type: None,
            template: "👤 Members: {count}".to_string(),
            role_target_id: None,
            goal_target: Some(1000),
            kinds: Vec::new(),
        }
    }
}

impl OwnCounter {
    fn with_kinds(mut self) -> Self {
        self.kinds = KINDS
            .iter()
            .map(|(value, name)| SelectOption::of(value, name, *value == self.kind))
            .collect();
        self
    }
}

pub async fn load(visit: &Visit) -> Option<Counters> {
    let (answer, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        form_choices::places(visit),
        form_choices::voice_channels(visit),
        form_choices::roles(visit),
    );
    let answer = answer?;
    let mut saved = answer.stats_config.unwrap_or_default();
    let own: Vec<OwnCounter> = saved
        .remove("customStats")
        .and_then(|own| serde_json::from_value(own).ok())
        .unwrap_or_default();
    let category_id = id_in(&saved, "categoryId");
    let counters: Vec<Counter> = COUNTERS
        .iter()
        .map(|(key, label, example, usual)| Counter {
            key,
            label: text(label),
            is_on: saved
                .get(&format!("{key}Enabled"))
                .and_then(Value::as_bool)
                .unwrap_or_else(|| id_in(&saved, &format!("{key}ChannelId")).is_some()),
            channel_id: id_in(&saved, &format!("{key}ChannelId")),
            template: saved
                .get(&format!("{key}Template"))
                .and_then(Value::as_str)
                .unwrap_or(usual)
                .to_string(),
            example: text_with(example, &[("count", COUNT)]),
            counts_role: *key == "role",
            role_id: id_in(&saved, "roleTargetId").filter(|_| *key == "role"),
        })
        .collect();
    // The bot makes a channel for each empty one, even for a counter turned off.
    saved.retain(|name, value| {
        !name.ends_with("ChannelId") || value.as_str().is_some_and(|id| !id.is_empty())
    });
    let voices_saved: Vec<_> = counters
        .iter()
        .map(|counter| &counter.channel_id)
        .chain(own.iter().map(|counter| &counter.channel_id))
        .collect();
    let roles_saved: Vec<_> = counters
        .iter()
        .map(|counter| &counter.role_id)
        .chain(own.iter().map(|counter| &counter.role_target_id))
        .collect();
    Some(Counters {
        is_on: answer.stats_enabled,
        categories: keeping(places.unwrap_or_default().categories, &[&category_id], ""),
        voices: keeping(voices.unwrap_or_default(), &voices_saved, ""),
        roles: keeping(roles.unwrap_or_default(), &roles_saved, ""),
        category_id,
        kept: json!({ "statsConfig": saved, "statsConfig.customStats": [] }).to_string(),
        counters,
        own: own.into_iter().map(OwnCounter::with_kinds).collect(),
        new: OwnCounter::default().with_kinds(),
        count_hint: text_with("cm_count_placeholder_hint", &[("code", COUNT)]),
        goal_hint: text_with("cm_goal_placeholder_hint", &[("code", GOAL)]),
        name_example: text_with("cm_template_name_placeholder", &[("count", COUNT)]),
        goal_example: text_with(
            "cm_template_goal_placeholder",
            &[("count", COUNT), ("goal", GOAL)],
        ),
    })
}

/// An id left empty is none.
fn id_in(saved: &Map<String, Value>, name: &str) -> Option<String> {
    saved
        .get(name)
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}
