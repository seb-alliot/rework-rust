//! Who may enter a draw: the conditions a draw or a template stores, read
//! again as `normalizeConditions` of the bot's `giveawayConditions.ts` does.
//! A condition that can't be used is left out rather than failing at the
//! click.
use runique::prelude::serde_json::{Map, Value, json};

use base::common::web::sent_values::length;

const MOST_CONDITIONS: usize = 15;
const MOST_ROLES: usize = 25;
const LONGEST_TEXT: usize = 64;
const PERIODS: [&str; 4] = ["total", "7d", "30d", "since_start"];

/// 15 to 25 digits.
fn is_identifier(id: &str) -> bool {
    (15..=25).contains(&id.len()) && id.bytes().all(|digit| digit.is_ascii_digit())
}

/// A text of 64 letters at most, without the spaces around it.
fn text_in(sent: Option<&Value>) -> Option<&str> {
    let text = sent?.as_str()?.trim();
    (!text.is_empty() && length(text) <= LONGEST_TEXT).then_some(text)
}

/// The roles named, each once: 1 to 25.
fn roles_in(sent: Option<&Value>) -> Option<Vec<&str>> {
    let mut roles: Vec<&str> = Vec::new();
    for role in sent?.as_array()?.iter().filter_map(Value::as_str) {
        if is_identifier(role) && !roles.contains(&role) {
            roles.push(role);
        }
    }
    (1..=MOST_ROLES).contains(&roles.len()).then_some(roles)
}

/// A whole number from 1 to `highest`, sent as a number.
fn whole_in(sent: Option<&Value>, highest: f64) -> Option<i64> {
    let number = sent?.as_f64()?;
    (number.fract() == 0.0 && (1.0..=highest).contains(&number)).then_some(number as i64)
}

fn usable_condition(sent: &Value) -> Option<Value> {
    let kind = sent.as_object()?.get("type")?.as_str()?;
    let of = |name: &str| sent.get(name);
    let mut kept = Map::new();
    match kind {
        "roles_all" | "roles_any" | "roles_none" => {
            kept.insert("roleIds".to_string(), json!(roles_in(of("roleIds"))?));
        }
        "account_age" | "member_age" => {
            kept.insert("days".to_string(), json!(whole_in(of("days"), 3650.0)?));
        }
        "booster" => {
            let mode = of("mode")?
                .as_str()
                .filter(|mode| ["required", "excluded"].contains(mode))?;
            kept.insert("mode".to_string(), json!(mode));
        }
        "avatar" | "banner" | "server_tag" | "topgg_vote" => {}
        "nickname_contains" | "status_contains" => {
            kept.insert("text".to_string(), json!(text_in(of("text"))?));
        }
        "messages" | "voice_minutes" => {
            let least = whole_in(of("min"), 10_000_000.0)?;
            let period = of("period")?
                .as_str()
                .filter(|period| PERIODS.contains(period))?;
            kept.insert("min".to_string(), json!(least));
            kept.insert("period".to_string(), json!(period));
        }
        "invites" | "level" | "xp" | "coins" | "reputation" => {
            kept.insert(
                "min".to_string(),
                json!(whole_in(of("min"), 2_000_000_000.0)?),
            );
        }
        "in_guild" => {
            let guild_id = of("guildId")?.as_str().filter(|id| is_identifier(id))?;
            kept.insert("guildId".to_string(), json!(guild_id));
            if let Some(name) = text_in(of("guildName")) {
                kept.insert("guildName".to_string(), json!(name));
            }
        }
        _ => return None,
    }
    kept.insert("type".to_string(), json!(kind));
    // The same group: one of its conditions is enough.
    if let Some(group) = text_in(of("group")) {
        kept.insert("group".to_string(), json!(group));
    }
    Some(Value::Object(kept))
}

/// The conditions sent, and how many of them can't be used: too many, or badly
/// filled in. What isn't a list counts for one.
pub(super) fn usable_conditions(sent: &Value) -> (Vec<Value>, usize) {
    let conditions = usable(sent);
    let count = match sent {
        Value::Null => 0,
        sent => sent.as_array().map_or(1, Vec::len),
    };
    let refused = count - conditions.len();
    (conditions, refused)
}

/// The conditions stored that can be used, 15 at most; none for what isn't a
/// list.
pub(super) fn usable(stored: &Value) -> Vec<Value> {
    stored
        .as_array()
        .map(|list| {
            list.iter()
                .take(MOST_CONDITIONS)
                .filter_map(usable_condition)
                .collect()
        })
        .unwrap_or_default()
}
