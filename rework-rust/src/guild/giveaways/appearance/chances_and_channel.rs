//! The extra chances of the roles, the channel, and the settings kept.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value, json};

use super::usable_appearance;
use base::common::{
    web::sent_values::{clamped, number},
    writing::format::is_discord_id,
};

/// Beyond this weight a draw is no longer one.
const HIGHEST_WEIGHT: f64 = 10.0;

const MOST_DAYS: i32 = 3650;

const HIGHEST_LEVEL: i32 = 1000;

/// Plausible Discord identifiers, each once.
fn role_ids(sent: &Value) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    for id in sent.as_array().into_iter().flatten() {
        let plausible = id.as_str().filter(|id| is_discord_id(id));
        if let Some(id) = plausible.filter(|id| !ids.contains(id)) {
            ids.push(id);
        }
    }
    ids
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedExtraChance<'a> {
    pub role_id: &'a str,
    pub weight: i64,
}

/// The extra chances of each role: a role counts once, with its last weight,
/// and a weight of 1 is no advantage.
pub(crate) fn extra_chances(sent: &Value) -> Vec<ListedExtraChance<'_>> {
    let mut by_role: Vec<(&str, i64)> = Vec::new();
    for entry in sent.as_array().into_iter().flatten() {
        let role = entry.get("roleId").and_then(Value::as_str);
        let Some(role) = role.filter(|role| is_discord_id(role)) else {
            continue;
        };
        let Some(weight) = number(entry.get("weight")) else {
            continue;
        };
        let weight = weight.trunc().clamp(1.0, HIGHEST_WEIGHT) as i64;
        if weight <= 1 {
            continue;
        }
        match by_role.iter_mut().find(|(known, _)| *known == role) {
            Some(known) => known.1 = weight,
            None => by_role.push((role, weight)),
        }
    }
    by_role
        .into_iter()
        .map(|(role, weight)| ListedExtraChance {
            role_id: role,
            weight,
        })
        .collect()
}

/// The identifier of a channel, `null` when it isn't plausible.
pub(crate) fn channel_id(sent: &Value) -> Value {
    match sent.as_str().filter(|id| is_discord_id(id)) {
        Some(id) => json!(id),
        None => Value::Null,
    }
}

/// What is usable of the settings of the draws in a free object: a key that
/// wasn't sent stays out, so that nothing it didn't carry is overwritten.
pub(crate) fn kept_settings(source: &Value) -> Map<String, Value> {
    let mut settings = usable_appearance(source);
    let Some(source) = source.as_object() else {
        return settings;
    };

    for key in ["managerRoleIds", "requiredRoleIds", "blockedRoleIds"] {
        if let Some(sent) = source.get(key) {
            settings.insert(key.to_string(), json!(role_ids(sent)));
        }
    }
    let thresholds = [
        ("minAccountAgeDays", MOST_DAYS),
        ("minMemberAgeDays", MOST_DAYS),
        ("minLevel", HIGHEST_LEVEL),
    ];
    for (key, highest) in thresholds {
        if source.contains_key(key) {
            settings.insert(
                key.to_string(),
                json!(clamped(source.get(key), 0..=highest, 0)),
            );
        }
    }
    for key in ["blockLinkedAccounts", "clanBonusEnabled", "showBonusRoles"] {
        if let Some(sent) = source.get(key) {
            settings.insert(key.to_string(), json!(sent.as_bool() == Some(true)));
        }
    }
    if let Some(sent) = source.get("bonusEntries") {
        settings.insert("bonusEntries".to_string(), json!(extra_chances(sent)));
    }
    if source.contains_key("clanBonusWeight") {
        // A weight of 1 gives nothing: 2 at least, so that the box and the draw agree.
        let weight = Ord::max(clamped(source.get("clanBonusWeight"), 0..=10, 0), 2);
        settings.insert("clanBonusWeight".to_string(), json!(weight));
    }
    if let Some(sent) = source.get("defaultChannelId") {
        settings.insert("defaultChannelId".to_string(), channel_id(sent));
    }
    settings
}
