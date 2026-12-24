//! What a season gives and gave, as it is written down. What can no longer be
//! read gives nothing, rather than a wrong reward (`@kotbo/shared`,
//! `seasons/config.ts`).
use runique::prelude::HashSet;
use runique::prelude::serde_json::{Value, json};

use base::common::writing::format::is_discord_id;

const MOST_REWARDS: usize = 10;
const LOWEST_RANK: i64 = 100;
const MOST_TIERS: usize = 5;
const HIGHEST_TIER_XP: i64 = 10_000_000;
const MOST_COINS: i64 = 1_000_000;

/// A whole number from `lowest` to `highest`.
fn whole_number_within(value: Option<&Value>, lowest: i64, highest: i64) -> Option<i64> {
    let number = value?.as_f64().filter(|number| number.fract() == 0.0)?;
    ((lowest as f64)..=(highest as f64))
        .contains(&number)
        .then_some(number as i64)
}

/// The rewards of a list, each under the number `named` gives it, sorted by
/// that number; none at all when one of them can't be read.
fn listed(stored: Option<&Value>, most: usize, named: &str, highest: i64) -> Option<Vec<Value>> {
    let stored = stored?.as_array().filter(|list| list.len() <= most)?;
    let mut seen: HashSet<i64> = HashSet::new();
    let mut rewards: Vec<(i64, Value)> = Vec::with_capacity(stored.len());
    for item in stored {
        let place = whole_number_within(item.get(named), 1, highest)?;
        let role_id = item.get("roleId").and_then(Value::as_str);
        let role_id = role_id.map(str::trim).filter(|role| !role.is_empty());
        if role_id.is_some_and(|role| !is_discord_id(role)) || !seen.insert(place) {
            return None;
        }
        let coins = match item.get("coins") {
            None | Some(Value::Null) => 0,
            sent => whole_number_within(sent, 0, MOST_COINS)?,
        };
        if role_id.is_none() && coins == 0 {
            return None;
        }
        let mut reward = json!({ "roleId": role_id, "coins": coins });
        reward[named] = json!(place);
        // Without a role, there is nothing to take back.
        if role_id.is_some() && item.get("rotate") == Some(&Value::Bool(true)) {
            reward["rotate"] = json!(true);
        }
        rewards.push((place, reward));
    }
    rewards.sort_by_key(|(place, _)| *place);
    Some(rewards.into_iter().map(|(_, reward)| reward).collect())
}

/// What each rank gives.
pub(crate) fn of_ranks(stored: Option<&Value>) -> Vec<Value> {
    listed(stored, MOST_REWARDS, "rank", LOWEST_RANK).unwrap_or_default()
}

/// What earning enough experience gives.
pub(crate) fn of_tiers(stored: Option<&Value>) -> Vec<Value> {
    listed(stored, MOST_TIERS, "minXp", HIGHEST_TIER_XP).unwrap_or_default()
}

/// Whether the field is missing or as `fits` wants it.
fn fits_if_sent(entry: &Value, field: &str, fits: fn(&Value) -> bool) -> bool {
    entry.get(field).is_none_or(fits)
}

fn is_outcome(entry: &Value) -> bool {
    let one_of = |field: &str, known: &[&str]| match entry.get(field) {
        Some(Value::Null) => true,
        Some(Value::String(status)) => known.contains(&status.as_str()),
        _ => false,
    };
    let is = |field: &str, fits: fn(&Value) -> bool| entry.get(field).is_some_and(fits);
    is("userId", Value::is_string)
        && is("rank", Value::is_number)
        && is("roleId", |role| role.is_null() || role.is_string())
        && is("coins", Value::is_number)
        && one_of("roleStatus", &["given", "blocked", "member_left", "failed"])
        && one_of("coinsStatus", &["given", "economy_off", "failed"])
        && fits_if_sent(entry, "rotate", Value::is_boolean)
        && fits_if_sent(entry, "tierXp", Value::is_number)
}

/// What the members really got at the end; an entry that can't be read is
/// left out.
pub(crate) fn given(stored: Option<&Value>) -> Vec<Value> {
    let stored = stored.and_then(Value::as_array).into_iter().flatten();
    stored.filter(|entry| is_outcome(entry)).cloned().collect()
}

/// The figures kept at the end, to compare the seasons.
pub(crate) fn figures(stored: Option<&Value>) -> Option<Value> {
    let figure = |name: &str| stored?.get(name).filter(|figure| figure.is_number());
    Some(json!({
        "participants": figure("participants")?,
        "totalXp": figure("totalXp")?,
        "topXp": figure("topXp")?,
    }))
}
