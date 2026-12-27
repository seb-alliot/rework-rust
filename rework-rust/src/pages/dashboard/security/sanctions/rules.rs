//! The articles of the rules a report names, as `lib/sanctions/reportRules.ts`.
//! A report keeps them as JSON in `brokenRules`, so that it still reads them
//! once an article is changed; the oldest wrote their ids one by line.
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

use super::saved::Rule;

/// The icon of an article, from its emoji or else from its words.
const EMOJI_ICONS: [(&str, &str); 10] = [
    ("⚠️", "alert-triangle"),
    ("⚠", "alert-triangle"),
    ("⛔", "ban"),
    ("🚫", "ban"),
    ("✅", "check-circle"),
    ("❌", "x"),
    ("📝", "edit-3"),
    ("📌", "pin"),
    ("⌛", "hourglass"),
    ("⏳", "hourglass"),
];

/// An article as a report shows it, and as `brokenRules` keeps it.
#[derive(Serialize, Clone)]
pub struct ShownRule {
    pub id: String,
    pub label: String,
    pub details: String,
    pub icon: &'static str,
    /// What `brokenRules` keeps of it, written by the page's script.
    pub kept: String,
}

/// An article, as `brokenRules` keeps it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept<'a> {
    description: &'a str,
    emoji: Option<&'a str>,
    id: &'a str,
    sort_order: i64,
    title: &'a str,
}

impl ShownRule {
    fn new(id: &str, label: &str, details: &str, emoji: Option<&str>, sort_order: i64) -> Self {
        let emoji = emoji.map(str::trim).filter(|emoji| !emoji.is_empty());
        let kept = Kept {
            description: details,
            emoji,
            id,
            sort_order,
            title: label,
        };
        Self {
            id: id.to_string(),
            label: label.to_string(),
            details: details.to_string(),
            icon: icon_of(emoji, label, details),
            kept: serde_json::to_string(&kept).unwrap_or_default(),
        }
    }
}

fn icon_of(emoji: Option<&str>, label: &str, details: &str) -> &'static str {
    if let Some(icon) =
        emoji.and_then(|emoji| EMOJI_ICONS.iter().find(|(known, _)| *known == emoji))
    {
        return icon.1;
    }
    let words = format!("{label} {details}").to_lowercase();
    let has = |part: &str| words.contains(part);
    if has("danger") || has("risque") {
        "alert-triangle"
    } else if has("spam") || has("publicité") {
        "megaphone"
    } else if has("harc") || has("menace") {
        "flag"
    } else if has("insulte") || has("provocation") {
        "frown"
    } else if has("fuite") || has("confident") {
        "lock"
    } else {
        "gavel"
    }
}

/// The articles turned on, in their order.
pub fn enabled_rules(rules: &[Rule]) -> Vec<ShownRule> {
    let mut on: Vec<&Rule> = rules.iter().filter(|rule| rule.enabled).collect();
    on.sort_by(|left, right| {
        left.sort_order
            .cmp(&right.sort_order)
            .then_with(|| left.title.cmp(&right.title))
    });
    on.into_iter()
        .map(|rule| {
            ShownRule::new(
                &rule.id,
                rule.title.trim(),
                rule.description.trim(),
                rule.emoji.as_deref(),
                rule.sort_order,
            )
        })
        .collect()
}

/// The articles a report names.
pub fn named(broken_rules: &str, offered: &[ShownRule]) -> Vec<ShownRule> {
    if let Ok(Value::Array(kept)) = serde_json::from_str(broken_rules.trim())
        && kept.iter().any(Value::is_object)
    {
        let kept = kept.iter().filter(|entry| entry.is_object());
        return kept.filter_map(|entry| kept_rule(entry, offered)).collect();
    }
    broken_rules
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(index, id)| {
            offered
                .iter()
                .find(|rule| rule.id == id)
                .cloned()
                .unwrap_or_else(|| {
                    ShownRule::new(&format!("legacy-{index}"), id, "", None, index as i64)
                })
        })
        .collect()
}

/// An article kept by a report, completed by the one offered today; `None` without an id.
fn kept_rule(entry: &Value, offered: &[ShownRule]) -> Option<ShownRule> {
    let written = |field: &str| {
        let value = entry[field].as_str().map(str::trim);
        value.filter(|value| !value.is_empty())
    };
    let id = written("id")?;
    let known = offered.iter().find(|rule| rule.id == id);
    let label = written("title").or_else(|| known.map(|rule| rule.label.as_str()));
    let details = written("description").or_else(|| known.map(|rule| rule.details.as_str()));
    Some(ShownRule::new(
        id,
        label.unwrap_or(id),
        details.unwrap_or_default(),
        entry["emoji"].as_str(),
        entry["sortOrder"].as_i64().unwrap_or(0),
    ))
}
