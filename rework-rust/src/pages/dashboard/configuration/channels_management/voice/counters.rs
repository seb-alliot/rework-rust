//! The voice channels whose name holds a figure of the server.
use runique::prelude::serde_json::{self, Map, Value};
use runique::prelude::*;

use crate::{
    PATH, answer,
    rows::{RowState, Which, keys, rows_in},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use forms_channels_management::COUNTED;
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

const COUNT: &str = "{count}";
const GOAL: &str = "{goal}";
/// The other counters the bot writes in a name.
const VARIABLES: &str = "{online} {bots} {vocal} {boosts} {restant} {messages7j} {invites} {topchatter} {topinviter} {topemoji} {date} {heure} {rebours:2026-12-31T20:00Z}";
/// The counters of the server's own, in the settings of all.
pub const OWN: &str = "customStats";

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

#[derive(Serialize)]
pub struct Counters {
    is_on: bool,
    category_id: Option<String>,
    categories: Vec<Choice>,
    voices: Vec<Choice>,
    roles: Vec<Choice>,
    counters: Vec<Counter>,
    own: Vec<OwnCounter>,
    /// Where one more comes from, and where they are changed.
    list: String,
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

/// One of the server's own, in a form of its own.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct OwnCounter {
    #[serde(skip_deserializing)]
    state: RowState,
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
            state: RowState::default(),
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
    fn of(saved: &Value, state: RowState) -> Self {
        let counter: Self = Self::deserialize(saved).unwrap_or_default();
        counter.drawn(state)
    }

    fn drawn(mut self, state: RowState) -> Self {
        self.state = state;
        self.kinds = COUNTED
            .iter()
            .map(|(value, name)| SelectOption::of(value, name, *value == self.kind))
            .collect();
        self
    }
}

/// What the forms send back as it was saved.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept<'a> {
    stats_config: &'a Map<String, Value>,
}

pub async fn load(visit: &Visit) -> Option<Counters> {
    let (answer, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        server_choices::places(visit),
        server_choices::voice_channels(visit),
        server_choices::roles(visit),
    );
    let answer = answer?;
    let mut saved = answer.stats_config.unwrap_or_default();
    let list = own_address(visit);
    let own = rows_in(&saved.remove(OWN).unwrap_or_default());
    let own: Vec<OwnCounter> = own
        .iter()
        .zip(keys(&own))
        .map(|(row, key)| OwnCounter::of(row, RowState::of(&list, &key)))
        .collect();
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
    leave_empty_channels(&mut saved);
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
        categories: with_missing_choices(
            places.unwrap_or_default().categories,
            &[&category_id],
            "",
        ),
        voices: with_missing_choices(voices.unwrap_or_default(), &voices_saved, ""),
        roles: with_missing_choices(roles.unwrap_or_default(), &roles_saved, ""),
        category_id,
        kept: serde_json::to_string(&Kept {
            stats_config: &saved,
        })
        .unwrap_or_default(),
        counters,
        own,
        list,
        count_hint: format!(
            "{} {}",
            text_with("cm_count_placeholder_hint", &[("code", COUNT)]),
            text_with("cm_counter_variables", &[("list", VARIABLES)])
        ),
        goal_hint: text_with("cm_goal_placeholder_hint", &[("code", GOAL)]),
        name_example: text_with("cm_template_name_placeholder", &[("count", COUNT)]),
        goal_example: text_with(
            "cm_template_goal_placeholder",
            &[("count", COUNT), ("goal", GOAL)],
        ),
    })
}

/// Where the counters of the server's own are changed.
pub fn own_address(visit: &Visit) -> String {
    link_to(visit.guild_id(), &format!("{PATH}/stats/own"))
}

/// The bot makes a channel for each empty one, even for a counter turned off.
pub fn leave_empty_channels(settings: &mut Map<String, Value>) {
    settings.retain(|name, value| {
        !name.ends_with("ChannelId") || value.as_str().is_some_and(|id| !id.is_empty())
    });
}

/// One of the server's own, and what it is drawn with.
pub async fn own_counter(visit: &Visit, which: Which) -> Option<(OwnCounter, Counters)> {
    let mut counters = Box::pin(load(visit)).await?;
    let own = match which {
        Which::New => OwnCounter::default().drawn(RowState::added(&counters.list)),
        Which::At(at) if at < counters.own.len() => counters.own.swap_remove(at),
        Which::At(_) => return None,
        Which::Sent(row, state) => OwnCounter::of(&row, state),
    };
    Some((own, counters))
}

/// An id left empty is none.
fn id_in(saved: &Map<String, Value>, name: &str) -> Option<String> {
    saved
        .get(name)
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}
