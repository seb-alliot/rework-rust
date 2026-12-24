//! How a thread is named.
use runique::prelude::{
    serde_json::{Value, from_value, json},
    *,
};

use super::{
    edited::{LIMITS, Limits, options_with_picked},
    saved::{Answer, NamingRule},
};
use crate::{
    Tab,
    rows::{RowState, Which, rule_keys},
};
use formulaires::channels_management::{NAMED_BY, WITH_VALUE};
use guild_channels::threads::auto_threads;
use guild_core::access::Own;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::SelectOption,
    page::{member_visit::Visit, page_links::link_to},
};

pub(super) const MARKS: &str =
    "{displayName} {username} {firstLine} {content} {embedTitle} {channel} {date} {time} {count}";

pub(super) const NAMINGS: [(&str, &str); 5] = [
    ("first_line", "at_naming_first_line"),
    ("author", "at_naming_author"),
    ("author_first_line", "at_naming_author_first_line"),
    ("date", "at_naming_date"),
    ("custom", "at_naming_custom"),
];

/// What a condition looks at, with what it asks for: a text, a pattern (`regex`),
/// a `number`, `roles` or `users`.
pub(super) const CONDITIONS: [(&str, &str, &str); 15] = [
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

#[derive(Serialize)]
pub(super) struct ConditionKind {
    pub(super) value: &'static str,
    pub(super) label: String,
    pub(super) asks: &'static str,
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
pub(super) struct Tried {
    pub(super) id: Option<String>,
    pub(super) name: String,
    pub(super) is_edited: bool,
    pub(super) up: String,
    pub(super) down: String,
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

impl RuleRow {
    pub(super) fn of(rule: &Value, state: RowState) -> Self {
        let rule: NamingRule = from_value(rule.clone()).unwrap_or_default();
        Self {
            state,
            value: rule.value.clone().unwrap_or_default(),
            kinds: options_with_picked(&NAMED_BY, &rule.kind),
            has_value: WITH_VALUE.contains(&rule.kind.as_str()),
        }
    }

    pub(super) fn all(rows: &[Value], list: &str) -> Vec<Self> {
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

pub(super) fn naming_list(here: &str, id: &str) -> String {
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
