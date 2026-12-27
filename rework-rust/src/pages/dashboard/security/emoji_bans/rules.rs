//! A rule in the list, and the form that adds one.
use runique::{http::request::Request as Page, prelude::*};

use super::bot_answers::Rule;
use guild_automod::formulaires::EmojiBan;
use tools::writing::translated_texts::text;

/// The sanctions, with their label.
pub(super) const ACTIONS: [(&str, &str); 7] = [
    ("DELETE", "eb_action_delete"),
    ("WARN", "eb_action_warn"),
    ("TIMEOUT", "eb_action_timeout"),
    ("JAIL", "eb_action_jail"),
    ("KICK", "eb_action_kick"),
    ("SOFTBAN", "eb_action_softban"),
    ("BAN", "eb_action_ban"),
];

/// Those that last a while.
pub const WITH_DURATION: &str = "TIMEOUT BAN JAIL";

/// How long the sanction of a new rule lasts, unless it is changed.
const USUAL_MINUTES: &str = "60";

#[derive(Serialize)]
pub(super) struct Action {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
pub(super) struct ShownRule {
    pub(super) id: String,
    pub(super) kind: &'static str,
    /// The emoji itself, for those written as text.
    unicode: String,
    pub(super) icon_url: Option<String>,
    icon: &'static str,
    pub(super) name: String,
    kind_label: String,
    action: String,
    /// What the field of the duration holds: the saved one, or 60 for a
    /// sanction that doesn't last yet.
    duration: String,
    has_duration: bool,
    /// What a change sends besides the sanction: `EmojiBan::PICKED`.
    picked: String,
}

/// What the bot's form reads as its own `Picked`.
#[derive(Serialize)]
struct Picked<'a> {
    icon_url: Option<&'a str>,
    key: &'a str,
    kind: &'a str,
    name: Option<&'a str>,
}

pub(super) fn picked_emoji(
    kind: &str,
    key: &str,
    name: Option<&str>,
    icon_url: Option<&str>,
) -> String {
    let picked = Picked {
        icon_url,
        key,
        kind,
        name,
    };
    serde_json::to_string(&picked).unwrap_or_default()
}

/// The form that adds a rule, as it opens.
pub(super) fn new_rule(request: &Page) -> EmojiBan {
    let mut form: EmojiBan = request.form(EmojiBan::NAME);
    form.clear();
    form.add_value("duration_min", USUAL_MINUTES);
    form
}

pub(super) fn actions() -> Vec<Action> {
    ACTIONS
        .into_iter()
        .map(|(value, label)| Action {
            value,
            label: text(label),
        })
        .collect()
}

pub(super) fn shown_rule(rule: Rule) -> ShownRule {
    let (kind, kind_label) = match rule.kind.as_str() {
        "EMOJI" => ("EMOJI", "eb_kind_emoji"),
        "UNICODE" => ("UNICODE", "eb_kind_unicode"),
        "STICKER" => ("STICKER", "eb_kind_sticker"),
        _ => ("SOURCE_GUILD", "eb_kind_server"),
    };
    let named = rule.name.clone().unwrap_or_else(|| rule.key.clone());
    let has_duration = WITH_DURATION.split(' ').any(|action| action == rule.action);
    ShownRule {
        id: rule.id,
        kind,
        unicode: if kind == "UNICODE" {
            rule.key.clone()
        } else {
            String::new()
        },
        icon: if kind == "SOURCE_GUILD" {
            "globe"
        } else {
            "smile"
        },
        name: if kind == "EMOJI" {
            format!(":{named}:")
        } else {
            named
        },
        kind_label: text(kind_label),
        duration: match (has_duration, rule.duration_min) {
            (_, Some(minutes)) => minutes.to_string(),
            (true, None) => String::new(),
            (false, None) => "60".to_string(),
        },
        has_duration,
        picked: picked_emoji(
            &rule.kind,
            &rule.key,
            rule.name.as_deref(),
            rule.icon_url.as_deref(),
        ),
        icon_url: rule.icon_url,
        action: rule.action,
    }
}
