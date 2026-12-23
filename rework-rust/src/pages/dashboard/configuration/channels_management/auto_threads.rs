//! The threads the bot opens under new messages: one form for the rules of a
//! channel. The address says which one is edited (`?config=`).
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{
    Asked,
    choice_cards::{Card, Described, cards},
};
use crate::guild::access::Own;
use crate::guild::channels::auto_threads;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::{
    common::format::is_discord_id,
    pages::dashboard::shared::{
        form_choices::{self, Choice, SelectOption, channel_name, keeping},
        member_visit::Visit,
        translated_texts::{text, text_with},
    },
};

/// In the address, one that isn't saved yet.
pub const NEW: &str = "new";

/// The limits of the bot (`packages/shared/src/autoThread`).
#[derive(Serialize)]
struct Limits {
    name: u32,
    rules: u32,
    rule: u32,
    shortest_delay: u32,
    longest_delay: u32,
    warning: u32,
    condition: u32,
    depth: u32,
}

const LIMITS: Limits = Limits {
    name: 80,
    rules: 5,
    rule: 100,
    shortest_delay: 5,
    longest_delay: 3600,
    warning: 500,
    condition: 200,
    depth: 3,
};

const MARKS: &str =
    "{displayName} {username} {firstLine} {content} {embedTitle} {channel} {date} {time} {count}";

const TRIGGERS: [Described; 5] = [
    ("all", "at_trigger_all", &["at_trigger_all_hint"]),
    ("text", "at_trigger_text", &["at_trigger_text_hint"]),
    ("links", "at_trigger_links", &["at_trigger_links_hint"]),
    ("media", "at_trigger_media", &["at_trigger_media_hint"]),
    ("custom", "at_trigger_custom", &["at_trigger_custom_hint"]),
];
const REFUSED: [Described; 3] = [
    ("keep", "at_reject_keep", &["at_reject_keep_hint"]),
    ("warn", "at_reject_warn", &["at_reject_warn_hint"]),
    ("delete", "at_reject_delete", &["at_reject_delete_hint"]),
];
const NAMINGS: [(&str, &str); 5] = [
    ("first_line", "at_naming_first_line"),
    ("author", "at_naming_author"),
    ("author_first_line", "at_naming_author_first_line"),
    ("date", "at_naming_date"),
    ("custom", "at_naming_custom"),
];
const RULES: [(&str, &str); 4] = [
    ("template", "at_rule_template"),
    ("first_line", "at_rule_first_line"),
    ("embed_title", "at_rule_embed_title"),
    ("regex", "at_rule_regex"),
];
/// In minutes.
pub const ARCHIVES: [(i64, &str); 4] = [
    (60, "at_archive_1h"),
    (1440, "at_archive_24h"),
    (4320, "at_archive_3d"),
    (10_080, "at_archive_1w"),
];
const RENAMERS: [(&str, &str); 3] = [
    ("moderators", "at_rename_moderators"),
    ("author_and_moderators", "at_rename_author"),
    ("everyone", "at_rename_everyone"),
];
/// What a condition looks at, with what it asks for: a text, a pattern (`regex`),
/// a `number`, `roles` or `users`.
const CONDITIONS: [(&str, &str, &str); 15] = [
    ("always", "at_cond_always", ""),
    ("has_text", "at_cond_has_text", ""),
    ("has_link", "at_cond_has_link", ""),
    ("has_media", "at_cond_has_media", ""),
    ("has_attachment", "at_cond_has_attachment", ""),
    ("contains", "at_cond_contains", "text"),
    ("starts_with", "at_cond_starts_with", "text"),
    ("matches_regex", "at_cond_matches_regex", "regex"),
    ("min_length", "at_cond_min_length", "number"),
    ("max_length", "at_cond_max_length", "number"),
    ("author_has_role", "at_cond_author_has_role", "roles"),
    ("author_is", "at_cond_author_is", "users"),
    ("is_bot", "at_cond_is_bot", ""),
    ("is_webhook", "at_cond_is_webhook", ""),
    ("is_reply", "at_cond_is_reply", ""),
];

/// `/auto-thread/configs`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    configs: Vec<Config>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Config {
    /// `None` until it is saved.
    id: Option<String>,
    channel_id: Option<String>,
    name: String,
    enabled: bool,
    trigger: String,
    conditions: Value,
    naming_mode: String,
    naming_rules: Option<Vec<NamingRule>>,
    archive_minutes: i64,
    rename_permission: String,
    allow_bots: bool,
    reject_action: String,
    reject_delay_seconds: i64,
    reject_message: Option<String>,
    position: i64,
    thread_count: i64,
}

/// `defaultAutoThreadConfig`.
impl Default for Config {
    fn default() -> Self {
        Self {
            id: None,
            channel_id: None,
            name: String::new(),
            enabled: true,
            trigger: "all".to_string(),
            conditions: Value::Null,
            naming_mode: "first_line".to_string(),
            naming_rules: None,
            archive_minutes: 1440,
            rename_permission: "moderators".to_string(),
            allow_bots: false,
            reject_action: "keep".to_string(),
            reject_delay_seconds: 60,
            reject_message: None,
            position: 0,
            thread_count: 0,
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct NamingRule {
    #[serde(rename(deserialize = "type"))]
    kind: String,
    #[serde(default)]
    value: Option<String>,
}

#[derive(Serialize)]
pub struct AutoThreads {
    /// Where a new one is written.
    new: String,
    /// What opens one: `config`, and the panel edited beside.
    picker: Picker,
    /// `None` when the server has none yet.
    edited: Option<Edited>,
}

/// The list one is picked from, sent as an address.
#[derive(Serialize)]
pub struct Picker {
    pub address: String,
    /// The one of the other list, kept.
    pub other: Option<String>,
    pub options: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Edited {
    settings: Config,
    /// Where it is once it is created, copied or deleted.
    opens: String,
    leaves: String,
    delete_text: String,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    triggers: Vec<Card>,
    /// As `conditions.js` reads it.
    conditions: String,
    condition_kinds: Vec<ConditionKind>,
    namings: Vec<SelectOption>,
    rules: Vec<RuleRow>,
    new_rule: RuleRow,
    rules_max: String,
    marks: String,
    archives: Vec<SelectOption>,
    renamers: Vec<SelectOption>,
    refused: Vec<Card>,
    warning_hint: String,
    warned: String,
    deleted: String,
    /// Those of the channel, in the order they are tried.
    order: Vec<Tried>,
    /// How many threads the next one follows.
    next: i64,
    limits: Limits,
}

#[derive(Serialize)]
struct ConditionKind {
    value: &'static str,
    label: String,
    asks: &'static str,
}

#[derive(Serialize)]
struct RuleRow {
    value: String,
    kinds: Vec<SelectOption>,
    has_value: bool,
}

#[derive(Serialize)]
struct Tried {
    id: Option<String>,
    name: String,
    is_edited: bool,
    up: String,
    down: String,
}

pub async fn load(visit: &Visit, here: &str, asked: &Asked) -> Option<AutoThreads> {
    let (answer, channels, roles) = tokio::join!(
        read_answer::<Answer>(auto_threads::read_configs(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::text_channels(visit),
        form_choices::roles(visit),
    );
    let configs = answer?.configs;
    let saved: Vec<_> = configs.iter().map(|config| &config.channel_id).collect();
    let channels = keeping(channels.unwrap_or_default(), &saved, "");
    let edited = if asked.config.as_deref() == Some(NEW) {
        Some(Config {
            name: text("at_default_name"),
            channel_id: asked.channel.clone().filter(|id| is_discord_id(id)),
            ..Config::default()
        })
    } else {
        configs
            .iter()
            .find(|config| config.id == asked.config)
            .or(configs.first())
            .cloned()
    };
    let at = Addresses {
        here,
        name: "config",
        other: ("panel", asked.panel.as_deref()),
    };
    let mut options: Vec<SelectOption> = configs
        .iter()
        .map(|config| SelectOption {
            value: config.id.clone().unwrap_or_default(),
            label: listed(&config.channel_id, &config.name, config.enabled, &channels),
            picked: edited.as_ref().is_some_and(|edited| edited.id == config.id),
        })
        .collect();
    if edited.as_ref().is_some_and(|edited| edited.id.is_none()) {
        options.push(SelectOption::of(NEW, "at_new_config", true));
    }
    Some(AutoThreads {
        new: at.new_one(
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited
            .map(|edited| Edited::of(edited, &configs, channels, roles.unwrap_or_default(), &at)),
    })
}

/// How one is named in its list.
pub fn listed(channel: &Option<String>, name: &str, is_on: bool, channels: &[Choice]) -> String {
    let channel = match channel {
        Some(id) => channel_name(id, channels),
        None => text("at_no_channel"),
    };
    let state = text(if is_on { "at_state_on" } else { "at_state_off" });
    format!("{channel} · {name} · {state}")
}

/// The addresses of one list, which keep what the other one shows.
pub struct Addresses<'a> {
    pub here: &'a str,
    pub name: &'static str,
    pub other: (&'static str, Option<&'a str>),
}

impl Addresses<'_> {
    /// `id` may be read in the answer of the bot: `{config.id}`.
    pub fn of(&self, id: &str) -> String {
        format!("{}?{}={id}{}", self.here, self.name, self.kept('&'))
    }

    /// Without one, the first is opened.
    pub fn first(&self) -> String {
        format!("{}{}", self.here, self.kept('?'))
    }

    pub fn new_one(&self, channel: Option<&str>) -> String {
        let address = self.of(NEW);
        match channel {
            Some(id) => format!("{address}&channel={id}"),
            None => address,
        }
    }

    pub fn picker(&self, options: Vec<SelectOption>) -> Picker {
        Picker {
            address: self.here.to_string(),
            other: self.other.1.map(str::to_string),
            options,
        }
    }

    fn kept(&self, mark: char) -> String {
        match self.other {
            (name, Some(id)) => format!("{mark}{name}={}", urlencoding::encode(id)),
            _ => String::new(),
        }
    }
}

/// The options `choices`, `picked` being the one of them.
pub fn picked(choices: &[(&str, &str)], picked: &str) -> Vec<SelectOption> {
    choices
        .iter()
        .map(|(value, name)| SelectOption::of(value, name, *value == picked))
        .collect()
}

pub fn archives(minutes: i64) -> Vec<SelectOption> {
    ARCHIVES
        .iter()
        .map(|(value, name)| SelectOption::of(&value.to_string(), name, *value == minutes))
        .collect()
}

impl RuleRow {
    fn of(rule: &NamingRule) -> Self {
        Self {
            value: rule.value.clone().unwrap_or_default(),
            kinds: picked(&RULES, &rule.kind),
            has_value: matches!(rule.kind.as_str(), "template" | "regex"),
        }
    }
}

impl Edited {
    fn of(
        settings: Config,
        configs: &[Config],
        channels: Vec<Choice>,
        roles: Vec<Choice>,
        at: &Addresses,
    ) -> Self {
        let marks = [
            ("user", "{user}"),
            ("channel", "{channel}"),
            ("delay", "{delay}"),
        ];
        let role_ids: Vec<_> = roles_of(&settings.conditions)
            .into_iter()
            .map(Some)
            .collect();
        Self {
            opens: at.of("{config.id}"),
            leaves: at.first(),
            delete_text: format!(
                "{}\n\n{}",
                text("at_delete_title"),
                text_with("at_delete_desc", &[("name", &settings.name)])
            ),
            channels,
            roles: keeping(roles, &role_ids.iter().collect::<Vec<_>>(), ""),
            triggers: cards(&TRIGGERS),
            conditions: settings.conditions.to_string(),
            condition_kinds: CONDITIONS
                .iter()
                .map(|(value, name, asks)| ConditionKind {
                    value,
                    label: text(name),
                    asks,
                })
                .collect(),
            namings: picked(&NAMINGS, &settings.naming_mode),
            rules: settings
                .naming_rules
                .iter()
                .flatten()
                .map(RuleRow::of)
                .collect(),
            new_rule: RuleRow::of(&NamingRule {
                kind: "template".to_string(),
                value: Some("{displayName}".to_string()),
            }),
            rules_max: text_with("at_rule_max", &[("max", &LIMITS.rules.to_string())]),
            marks: text_with("at_placeholders", &[("list", MARKS)]),
            archives: archives(settings.archive_minutes),
            renamers: picked(&RENAMERS, &settings.rename_permission),
            refused: cards(&REFUSED),
            warning_hint: text_with("at_reject_message_hint", &marks),
            warned: text_with("at_reject_message_placeholder_warn", &marks),
            deleted: text_with("at_reject_message_placeholder_delete", &marks),
            order: order(&settings, configs),
            next: settings.thread_count + 1,
            limits: LIMITS,
            settings,
        }
    }
}

/// The roles the conditions name, at any depth.
fn roles_of(condition: &Value) -> Vec<String> {
    if condition["type"] == "author_has_role" {
        return strings(&condition["ids"]);
    }
    let children = condition["children"].as_array();
    children.into_iter().flatten().flat_map(roles_of).collect()
}

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().into_iter().flatten();
    items
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn order(edited: &Config, configs: &[Config]) -> Vec<Tried> {
    let mut tried: Vec<&Config> = configs
        .iter()
        .filter(|config| edited.id.is_some() && config.channel_id == edited.channel_id)
        .collect();
    tried.sort_by_key(|config| config.position);
    tried
        .into_iter()
        .map(|config| {
            let named = |name| text_with(name, &[("name", &config.name)]);
            Tried {
                name: if config.enabled {
                    config.name.clone()
                } else {
                    format!("{} · {}", config.name, text("at_state_off"))
                },
                is_edited: config.id == edited.id,
                up: named("at_order_up"),
                down: named("at_order_down"),
                id: config.id.clone(),
            }
        })
        .collect()
}
