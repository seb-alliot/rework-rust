//! The roles given once a threshold is reached, inside the form of a page: lines with
//! their own numbered fields, `tier_0_threshold`…, drawn by the component `role_tiers`.
//! The route takes the whole list: it refuses a threshold or a role used twice.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::settings_parts::{field_text, numbers_sent};

/// The bot's own limit.
pub const MOST_TIERS: usize = 20;
/// The tiers as the page showed them, `threshold:role` each.
const SHOWN: &str = "tiers_shown";

/// The name of a field of the line `at`: `threshold` or `role`.
pub fn tier_field(at: usize, part: &str) -> String {
    format!("tier_{at}_{part}")
}

pub fn tiers_as_text<'a>(tiers: impl Iterator<Item = (i64, &'a str)>) -> String {
    let tiers: Vec<String> = tiers
        .map(|(threshold, role)| format!("{threshold}:{role}"))
        .collect();
    tiers.join(" ")
}

pub fn add_tier_lines(form: &mut Forms) {
    form.field(&TextField::plaintext(SHOWN));
    for at in 0..MOST_TIERS {
        form.field(&NumericField::float(&tier_field(at, "threshold")));
        form.field(&TextField::plaintext(&tier_field(at, "role")));
    }
}

/// The tiers written; `None` when they are those the page showed. They aren't sent
/// then: one whose role was deleted on Discord would have everything refused.
pub fn tiers_sent(form: &Forms) -> Option<Value> {
    let mut lines = Vec::new();
    for at in 0..MOST_TIERS {
        let threshold = tier_field(at, "threshold");
        let role = field_text(form, &tier_field(at, "role"));
        if field_text(form, &threshold).is_empty() && role.is_empty() {
            continue;
        }
        let threshold = numbers_sent(form, &[&threshold]).remove(&threshold);
        lines.push((threshold.unwrap_or(Value::Null), role));
    }
    let same = lines.iter().map(|(threshold, role)| {
        // One that isn't a whole number is never what was shown.
        (threshold.as_i64().unwrap_or(-1), *role)
    });
    if tiers_as_text(same) == field_text(form, SHOWN) {
        return None;
    }
    let tiers: Vec<Value> = lines
        .iter()
        .map(|(threshold, role)| json!({ "threshold": threshold, "roleId": role }))
        .collect();
    Some(json!(tiers))
}
