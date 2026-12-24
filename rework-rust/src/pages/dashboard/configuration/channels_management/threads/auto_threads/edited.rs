//! The form of the rules of a channel.
use runique::prelude::{serde_json::Value, *};

use super::{
    Addresses,
    naming::{CONDITIONS, ConditionKind, MARKS, NAMINGS, RuleRow, Tried, naming_list},
    saved::Config,
};
use crate::choice_cards::{Described, cards};
use formulaires::channels_management::LONGEST_RULE;
use pages_core::dashboard::shared::{
    forms::{
        form_choices::{Choice, SelectOption, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    writing::translated_texts::{text, text_with},
};

/// The limits of the bot (`packages/shared/src/autoThread`).
#[derive(Serialize)]
pub struct Limits {
    pub(super) name: u32,
    rules: u32,
    rule: u32,
    shortest_delay: u32,
    longest_delay: u32,
    warning: u32,
    condition: u32,
    depth: u32,
}

pub(super) const LIMITS: Limits = Limits {
    name: 80,
    rules: 5,
    rule: LONGEST_RULE,
    shortest_delay: 5,
    longest_delay: 3600,
    warning: 500,
    condition: 200,
    depth: 3,
};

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

#[derive(Serialize)]
pub(super) struct Edited {
    pub(super) settings: Config,
    /// Where all of them are changed, and what follows: the one shown.
    pub(super) list: String,
    pub(super) shown: String,
    pub(super) delete_text: String,
    pub(super) channels: Vec<Choice>,
    pub(super) roles: Vec<Choice>,
    pub(super) triggers: Vec<ChoiceCard>,
    /// As `conditions.js` reads it.
    pub(super) conditions: String,
    pub(super) condition_kinds: Vec<ConditionKind>,
    pub(super) namings: Vec<SelectOption>,
    pub(super) rules: Vec<RuleRow>,
    /// Whether they aren't those it was last saved with.
    pub(super) has_changed_rows: bool,
    /// Where one more comes from, and where they are changed.
    pub(super) naming: String,
    pub(super) rules_max: String,
    pub(super) marks: String,
    pub(super) archives: Vec<SelectOption>,
    pub(super) renamers: Vec<SelectOption>,
    pub(super) refused: Vec<ChoiceCard>,
    pub(super) warning_hint: String,
    pub(super) warned: String,
    pub(super) deleted: String,
    /// Those of the channel, in the order they are tried.
    pub(super) order: Vec<Tried>,
    /// How many threads the next one follows.
    pub(super) next: i64,
    pub(super) limits: Limits,
}

/// The options `choices`, `picked` being the one of them.
pub fn options_with_picked(choices: &[(&str, &str)], picked: &str) -> Vec<SelectOption> {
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

impl Edited {
    pub(super) fn of(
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
            roles: with_missing_choices(roles, &role_ids.iter().collect::<Vec<_>>(), ""),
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
            namings: options_with_picked(&NAMINGS, &settings.naming_mode),
            rules: RuleRow::all(
                settings.naming_rules.as_deref().unwrap_or_default(),
                &naming,
            ),
            has_changed_rows: false,
            naming,
            rules_max: text_with("at_rule_max", &[("max", &LIMITS.rules.to_string())]),
            marks: text_with("at_placeholders", &[("list", MARKS)]),
            archives: archives(settings.archive_minutes),
            renamers: options_with_picked(&RENAMERS, &settings.rename_permission),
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
