//! A configuration as it was sent, checked with the rules the bot reads it by
//! (`normalizeAutoThreadConfig`). What is missing or unknown takes its usual value; what
//! can't be guessed refuses it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::ActiveModel;
use crate::discord_id;
use base_web::response::Failure;
use base_writing::{
    patterns,
    sent_values::{clamped, cut_text, length, number},
};

const LONGEST_NAME: usize = 80;
pub(super) const LONGEST_PATTERN: usize = 200;
const LONGEST_CONDITION: usize = 200;
const LONGEST_RULE: usize = 100;
const LONGEST_REFUSAL: usize = 500;
const MOST_CONDITIONS: usize = 20;
const DEEPEST_GROUP: usize = 3;
const MOST_IDS: usize = 25;
pub(super) const MOST_RULES: usize = 5;

/// The minutes Discord takes before it archives a thread.
const ARCHIVE_MINUTES: [i32; 4] = [60, 1440, 4320, 10080];
const USUAL_ARCHIVE_MINUTES: i32 = 1440;

// The first one of each list stands for what isn't known.
const TRIGGERS: [&str; 5] = ["all", "text", "links", "media", CUSTOM];
const NAMING_MODES: [&str; 5] = ["first_line", "author", "author_first_line", "date", CUSTOM];
const NAMING_RULES: [&str; 4] = ["template", "first_line", "embed_title", PATTERN];
const WHO_RENAMES: [&str; 3] = ["moderators", "author_and_moderators", "everyone"];
const WHEN_REFUSED: [&str; 3] = ["keep", "warn", "delete"];
pub(super) const CUSTOM: &str = "custom";
/// The rule that reads a pattern.
pub(super) const PATTERN: &str = "regex";

const CONDITIONS: [(&str, Takes); 15] = [
    ("always", Takes::Nothing),
    ("has_text", Takes::Nothing),
    ("has_link", Takes::Nothing),
    ("has_media", Takes::Nothing),
    ("has_attachment", Takes::Nothing),
    ("contains", Takes::Text),
    ("starts_with", Takes::Text),
    ("matches_regex", Takes::Pattern),
    ("min_length", Takes::Number),
    ("max_length", Takes::Number),
    ("author_has_role", Takes::Ids),
    ("author_is", Takes::Ids),
    ("is_bot", Takes::Nothing),
    ("is_webhook", Takes::Nothing),
    ("is_reply", Takes::Nothing),
];

#[derive(Clone, Copy, PartialEq)]
enum Takes {
    Nothing,
    Text,
    Pattern,
    Number,
    Ids,
}

/// What refuses a configuration, as `dashboard.at_err_{code}` tells it.
type Code = &'static str;

pub(super) fn refused(code: Code) -> Failure {
    let why = t(&format!("dashboard.at_err_{code}"));
    Failure::refused_with(StatusCode::BAD_REQUEST, &why, Some(code))
}

fn known(list: &[&'static str], sent: &Value) -> &'static str {
    let sent = sent.as_str();
    let found = list.iter().find(|one| Some(**one) == sent);
    found.unwrap_or(&list[0])
}

/// A configuration once checked, but its server, its channel and its place.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
    pub name: String,
    pub enabled: bool,
    pub trigger: String,
    pub conditions: Option<Value>,
    pub naming_mode: String,
    pub naming_rules: Vec<Value>,
    pub archive_minutes: i32,
    pub rename_permission: String,
    pub allow_bots: bool,
    pub reject_action: String,
    pub reject_delay_seconds: i32,
    pub reject_message: Option<String>,
}

/// The columns of the configuration sent, but its server, its channel and its place.
pub(super) fn configuration_in(sent: &Value) -> Result<ActiveModel, Failure> {
    let checked = checked(sent).map_err(refused)?;
    Ok(ActiveModel {
        name: Set(checked.name),
        enabled: Set(checked.enabled),
        trigger: Set(checked.trigger),
        conditions: Set(checked.conditions),
        naming_mode: Set(checked.naming_mode),
        naming_rules: Set(Some(Value::Array(checked.naming_rules))),
        archive_minutes: Set(checked.archive_minutes),
        rename_permission: Set(checked.rename_permission),
        allow_bots: Set(checked.allow_bots),
        reject_action: Set(checked.reject_action),
        reject_delay_seconds: Set(checked.reject_delay_seconds),
        reject_message: Set(checked.reject_message),
        ..Default::default()
    })
}

pub(super) fn checked(sent: &Value) -> Result<Configuration, Code> {
    let name = sent["name"].as_str().unwrap_or("Configuration");
    let name = cut_text(name.trim(), LONGEST_NAME);
    if name.is_empty() {
        return Err("name_required");
    }

    let trigger = known(&TRIGGERS, &sent["trigger"]);
    let conditions = match &sent["conditions"] {
        tree @ (Value::Object(_) | Value::Array(_)) => match condition(tree, 0, &mut 0) {
            Ok(tree) => Some(tree),
            Err(code) if trigger == CUSTOM => return Err(code),
            // Nothing reads it: it is forgotten.
            Err(_) => None,
        },
        _ => None,
    };

    let naming_mode = known(&NAMING_MODES, &sent["namingMode"]);
    let rules = sent["namingRules"].as_array();
    let rules = rules.map(Vec::as_slice).unwrap_or_default();
    if rules.len() > MOST_RULES {
        return Err("naming_rules_too_many");
    }
    let mut naming_rules = Vec::new();
    for rule in rules {
        match naming_rule(rule) {
            Ok(rule) => naming_rules.push(rule),
            Err(code) if naming_mode == CUSTOM => return Err(code),
            Err(_) => {}
        }
    }

    let minutes = number(sent.get("archiveMinutes"));
    let minutes = ARCHIVE_MINUTES
        .into_iter()
        .find(|one| minutes == Some(f64::from(*one)));
    let refusal = sent["rejectMessage"].as_str().unwrap_or_default();
    let refusal = cut_text(refusal.trim(), LONGEST_REFUSAL);
    Ok(Configuration {
        name: name.to_string(),
        enabled: sent["enabled"] != Value::Bool(false),
        trigger: trigger.to_string(),
        conditions,
        naming_mode: naming_mode.to_string(),
        naming_rules,
        archive_minutes: minutes.unwrap_or(USUAL_ARCHIVE_MINUTES),
        rename_permission: known(&WHO_RENAMES, &sent["renamePermission"]).to_string(),
        allow_bots: sent["allowBots"] == Value::Bool(true),
        reject_action: known(&WHEN_REFUSED, &sent["rejectAction"]).to_string(),
        reject_delay_seconds: clamped(sent.get("rejectDelaySeconds"), 5..=3600, 60),
        reject_message: (!refusal.is_empty()).then(|| refusal.to_string()),
    })
}

/// A condition, or a group of them. `met` counts all those of the tree.
fn condition(sent: &Value, depth: usize, met: &mut usize) -> Result<Value, Code> {
    if !(sent.is_object() || sent.is_array()) {
        return Err("condition_value_required");
    }
    *met += 1;
    if *met > MOST_CONDITIONS {
        return Err("conditions_too_large");
    }
    let is_reversed = sent["negate"] == Value::Bool(true);

    if sent["kind"].as_str() == Some("group") {
        if depth >= DEEPEST_GROUP {
            return Err("conditions_too_deep");
        }
        let children = sent["children"].as_array().into_iter().flatten();
        let children = children.map(|child| condition(child, depth + 1, met));
        let children = children.collect::<Result<Vec<_>, _>>()?;
        let op = known(&["all", "any"], &sent["op"]);
        return Ok(json!({
            "kind": "group", "op": op, "negate": is_reversed, "children": children,
        }));
    }

    let kind = sent["type"].as_str();
    let (kind, takes) = CONDITIONS
        .into_iter()
        .find(|(name, _)| Some(*name) == kind)
        .unwrap_or(CONDITIONS[0]);
    let mut rule = json!({ "kind": "rule", "type": kind, "negate": is_reversed });
    match takes {
        Takes::Nothing => {}
        Takes::Text | Takes::Pattern => {
            let value = sent["value"].as_str().unwrap_or_default();
            let value = cut_text(value, LONGEST_CONDITION);
            if value.trim().is_empty() {
                return Err("condition_value_required");
            }
            if takes == Takes::Pattern {
                check_pattern(value)?;
            }
            rule["value"] = value.into();
        }
        Takes::Number => {
            let number = clamped(sent.get("value"), 0..=4000, 0);
            rule["value"] = number.to_string().into();
        }
        Takes::Ids => {
            let ids = sent["ids"].as_array().into_iter().flatten();
            let ids = ids.filter_map(|id| discord_id(Some(id))).take(MOST_IDS);
            let mut each: Vec<&str> = Vec::new();
            for id in ids {
                if !each.contains(&id) {
                    each.push(id);
                }
            }
            if each.is_empty() {
                return Err("condition_value_required");
            }
            rule["ids"] = each.into();
        }
    }
    Ok(rule)
}

/// A rule that names threads.
pub(super) fn naming_rule(sent: &Value) -> Result<Value, Code> {
    let rule = unread_naming_rule(sent)?;
    if rule["type"] == PATTERN {
        check_pattern(rule["value"].as_str().unwrap_or_default())?;
    }
    Ok(rule)
}

/// The same, with what its kind takes and nothing else, before its pattern is checked.
pub(super) fn unread_naming_rule(sent: &Value) -> Result<Value, Code> {
    let kind = known(&NAMING_RULES, &sent["type"]);
    if matches!(kind, "first_line" | "embed_title") {
        return Ok(json!({ "type": kind }));
    }
    let value = cut_text(sent["value"].as_str().unwrap_or_default(), LONGEST_RULE);
    if value.trim().is_empty() {
        return Err("naming_rule_value_required");
    }
    Ok(json!({ "type": kind, "value": value }))
}

/// Refuses a pattern the bot couldn't read, or that could hold it for long.
fn check_pattern(pattern: &str) -> Result<(), Code> {
    if pattern.is_empty() || length(pattern) > LONGEST_PATTERN {
        Err("regex_invalid")
    } else if patterns::is_unsafe(pattern) {
        Err("regex_unsafe")
    } else if !patterns::is_readable(pattern) {
        Err("regex_invalid")
    } else {
        Ok(())
    }
}
