//! The threads the bot opens under new messages: one form for the rules of a
//! channel. The address says which one is edited (`?config=`).
use runique::prelude::serde_json::{Map, Value, from_value, json};
use runique::prelude::*;

use super::{
    Asked, Tab,
    choice_cards::{Card, Described, cards},
    rows::{RowState, Which, rule_keys},
    thread_drafts::with_settings,
};
use crate::formulaires::channels_management::{LONGEST_RULE, NAMED_BY, WITH_VALUE};
use crate::guild::access::Own;
use crate::guild::channels::{
    auto_threads,
    thread_drafts::{self, Draft, Making},
    thread_rows,
};
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, SelectOption, channel_name, keeping},
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{text, text_with},
};

/// In an address, the one that is started.
pub const NEW: &str = "new";

/// The limits of the bot (`packages/shared/src/autoThread`).
#[derive(Serialize)]
pub struct Limits {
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
    rule: LONGEST_RULE,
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
    id: Option<String>,
    /// Not saved yet: `id` is the one of its draft.
    #[serde(skip_deserializing)]
    is_draft: bool,
    channel_id: Option<String>,
    name: String,
    enabled: bool,
    trigger: String,
    conditions: Value,
    naming_mode: String,
    naming_rules: Option<Vec<Value>>,
    archive_minutes: i64,
    rename_permission: String,
    allow_bots: bool,
    reject_action: String,
    /// Left empty in a draft, it stays so until all of it is saved.
    reject_delay_seconds: Value,
    reject_message: Option<String>,
    position: i64,
    thread_count: i64,
}

/// `defaultAutoThreadConfig`.
impl Default for Config {
    fn default() -> Self {
        Self {
            id: None,
            is_draft: false,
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
            reject_delay_seconds: json!(60),
            reject_message: None,
            position: 0,
            thread_count: 0,
        }
    }
}

impl Config {
    fn drafted(draft: Draft) -> Self {
        let config: Option<Self> = with_settings(Map::new(), &draft);
        Self {
            id: Some(draft.id),
            is_draft: true,
            naming_rules: Some(draft.rows),
            ..config.unwrap_or_default()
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
    /// Where a new one is started, unless too many already are.
    new: String,
    is_full: bool,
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
    /// Where all of them are changed, and what follows: the one shown.
    list: String,
    shown: String,
    delete_text: String,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    triggers: Vec<Card>,
    /// As `conditions.js` reads it.
    conditions: String,
    condition_kinds: Vec<ConditionKind>,
    namings: Vec<SelectOption>,
    rules: Vec<RuleRow>,
    /// Whether they aren't those it was last saved with.
    has_changed_rows: bool,
    /// Where one more comes from, and where they are changed.
    naming: String,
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

/// A rule that names the threads, in a form of its own.
#[derive(Serialize)]
pub struct RuleRow {
    state: RowState,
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
    let Extension(engine) = visit.engine();
    let (answer, channels, roles, drafts) = tokio::join!(
        read_answer::<Answer>(auto_threads::read_configs(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::text_channels(visit),
        form_choices::roles(visit),
        thread_drafts::all(&engine, &visit.member, Making::Rules),
    );
    let configs = answer?.configs;
    let drafts: Vec<Config> = drafts.ok()?.into_iter().map(Config::drafted).collect();
    let listed_ones = || configs.iter().chain(&drafts);
    let saved: Vec<_> = listed_ones().map(|config| &config.channel_id).collect();
    let channels = keeping(channels.unwrap_or_default(), &saved, "");
    // The last one started comes back first, unless another one is asked for.
    let edited = listed_ones()
        .find(|config| config.id == asked.config)
        .or(drafts.last())
        .or(configs.first())
        .cloned();
    let has_changed_rows = match edited.as_ref().filter(|config| !config.is_draft) {
        Some(config) => {
            let id = config.id.as_deref().unwrap_or_default();
            let rules = config.naming_rules.as_deref().unwrap_or_default();
            let changed = thread_rows::have_changed(&engine, visit.guild_id(), id, rules);
            changed.await.ok()?
        }
        None => false,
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
    let named = drafts.iter().map(|draft| (&draft.id, &draft.name));
    let shown = edited.as_ref().and_then(|edited| edited.id.as_deref());
    options.extend(draft_options("at_new_config", named, shown));
    Some(AutoThreads {
        is_full: drafts.len() >= thread_drafts::MOST,
        new: at.start(
            "rules",
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited.map(|edited| Edited {
            has_changed_rows,
            ..Edited::of(edited, &configs, channels, roles.unwrap_or_default(), &at)
        }),
    })
}

/// What `reorder` takes once the rules `id` have moved one place among those of
/// their channel; `None` when they can't.
pub async fn moved(visit: &Visit, id: &str, goes_up: bool) -> Option<Value> {
    let read = auto_threads::read_configs(visit.engine(), Own(visit.member.clone()));
    let mut configs = read_answer::<Answer>(read).await?.configs;
    configs.sort_by_key(|config| config.position);
    let mut edited = configs.iter().filter(|each| each.id.as_deref() == Some(id));
    let channel = edited.next()?.channel_id.clone()?;
    let mut ids: Vec<String> = configs
        .into_iter()
        .filter(|config| config.channel_id.as_ref() == Some(&channel))
        .filter_map(|config| config.id)
        .collect();
    let from = ids.iter().position(|each| each == id)?;
    let to = if goes_up {
        from.checked_sub(1)?
    } else {
        from + 1
    };
    if to >= ids.len() {
        return None;
    }
    ids.swap(from, to);
    Some(json!({ "channelId": channel, "ids": ids }))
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

/// Those of the drafts, each with its id and its name: told apart once there are
/// several.
pub fn draft_options<'a>(
    new: &str,
    drafts: impl ExactSizeIterator<Item = (&'a Option<String>, &'a String)>,
    shown: Option<&str>,
) -> Vec<SelectOption> {
    let new = text(new);
    let is_alone = drafts.len() == 1;
    let numbered = drafts.enumerate();
    numbered
        .map(|(at, (id, name))| SelectOption {
            value: id.clone().unwrap_or_default(),
            label: if is_alone {
                new.clone()
            } else {
                format!("{new} {} · {name}", at + 1)
            },
            picked: id.as_deref() == shown,
        })
        .collect()
}

/// The addresses of one list, which keep what the other one shows.
pub struct Addresses<'a> {
    pub here: &'a str,
    pub name: &'static str,
    pub other: (&'static str, Option<&'a str>),
}

impl Addresses<'_> {
    /// What comes after the address of a page or of a form, for the one of this
    /// `id`.
    pub fn shown(&self, id: Option<&str>) -> String {
        let kept = match self.other {
            (name, Some(id)) => format!("&{name}={}", urlencoding::encode(id)),
            _ => String::new(),
        };
        format!("?{}={}{kept}", self.name, id.unwrap_or(NEW))
    }

    /// Where a new one is started, in the list at the address `list`.
    pub fn start(&self, list: &str, channel: Option<&str>) -> String {
        let address = format!("{}/{list}/{NEW}/start{}", self.here, self.shown(None));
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
    fn of(rule: &Value, state: RowState) -> Self {
        let rule: NamingRule = from_value(rule.clone()).unwrap_or_default();
        Self {
            state,
            value: rule.value.clone().unwrap_or_default(),
            kinds: picked(&NAMED_BY, &rule.kind),
            has_value: WITH_VALUE.contains(&rule.kind.as_str()),
        }
    }

    fn all(rows: &[Value], list: &str) -> Vec<Self> {
        rows.iter()
            .zip(rule_keys(rows))
            .map(|(rule, key)| Self::of(rule, RowState::of(list, &key)))
            .collect()
    }
}

/// Where the rules that name the threads of the configuration `id` are changed.
pub fn naming_address(visit: &Visit, id: &str) -> String {
    let here = link_to(visit.guild_id(), &Tab::AutoThread.path());
    naming_list(&here, id)
}

fn naming_list(here: &str, id: &str) -> String {
    format!("{here}/rules/{}/naming", urlencoding::encode(id))
}

/// What another one starts with.
pub fn usual_rule() -> Value {
    json!({ "type": "template", "value": "{displayName}" })
}

/// One of the rules `rows`, or another, and what it is drawn with.
pub fn one_rule(list: &str, which: Which, rows: &[Value]) -> (RuleRow, Limits) {
    let rule = match which {
        Which::New => RuleRow::of(&usual_rule(), RowState::added(list)),
        Which::At(at) => RuleRow::all(rows, list).swap_remove(at),
        Which::Sent(rule, state) => RuleRow::of(&rule, state),
    };
    (rule, LIMITS)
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
        let naming = naming_list(at.here, settings.id.as_deref().unwrap_or_default());
        let role_ids: Vec<_> = roles_of(&settings.conditions)
            .into_iter()
            .map(Some)
            .collect();
        Self {
            list: format!("{}/rules", at.here),
            shown: at.shown(settings.id.as_deref()),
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
            rules: RuleRow::all(
                settings.naming_rules.as_deref().unwrap_or_default(),
                &naming,
            ),
            has_changed_rows: false,
            naming,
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
        .filter(|config| !edited.is_draft && config.channel_id == edited.channel_id)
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
