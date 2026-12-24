//! The articles of the rules a report names, as `lib/sanctions/reportRules.ts`.
//! A report keeps them as JSON in `brokenRules`, so that it still reads them
//! once an article is changed; the oldest wrote their ids one by line.
use runique::prelude::serde_json::{self, Value, json};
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

impl ShownRule {
    fn new(id: &str, label: &str, details: &str, emoji: Option<&str>, sort_order: i64) -> Self {
        let emoji = emoji.map(str::trim).filter(|emoji| !emoji.is_empty());
        let kept = json!({
            "id": id,
            "title": label,
            "description": details,
            "emoji": emoji,
            "sortOrder": sort_order,
        });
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
    let kept: Vec<Value> = serde_json::from_str::<Value>(broken_rules.trim())
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(Value::is_object)
        .collect();
    if !kept.is_empty() {
        return kept
            .iter()
            .filter_map(|entry| {
                let id = entry["id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|id| !id.is_empty())?;
                let known = offered.iter().find(|rule| rule.id == id);
                let written = |field: &str| {
                    entry[field]
                        .as_str()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                };
                let label = written("title")
                    .map(str::to_string)
                    .or_else(|| known.map(|rule| rule.label.clone()))
                    .unwrap_or_else(|| id.to_string());
                let details = written("description")
                    .map(str::to_string)
                    .or_else(|| known.map(|rule| rule.details.clone()))
                    .unwrap_or_default();
                let emoji = entry["emoji"].as_str().map(str::to_string);
                let sort_order = entry["sortOrder"].as_i64().unwrap_or(0);
                Some(ShownRule::new(
                    id,
                    &label,
                    &details,
                    emoji.as_deref(),
                    sort_order,
                ))
            })
            .collect();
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
