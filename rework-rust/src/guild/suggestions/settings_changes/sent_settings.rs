//! The settings as sent, read and checked.
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{t, tf},
};

use base_database::db::set_if_sent;
use base_discord::server_content::server::Server;
use base_web::response::Failure;
use base_writing::{
    format::is_discord_id,
    sent_values::{length, whole_in},
};
use entities_community_life::suggestion_config as config;

const LONGEST_COOLDOWN: i32 = 10_080;
const LONGEST_AGE: i32 = 365;
const MOST_XP: i32 = 5000;
const MOST_COINS: i32 = 100_000;
const THRESHOLDS: RangeInclusive<i32> = 2..=1000;
const MOST_CATEGORIES: usize = 10;
const LONGEST_CATEGORY: usize = 32;
const MOST_ROLES: usize = 25;

pub(super) fn channel(sent: &Value) -> Result<Option<String>, Failure> {
    if sent.is_null() {
        return Ok(None);
    }
    let id = sent.as_str().map(str::trim).filter(|id| is_discord_id(id));
    let id = id.ok_or_else(|| Failure::wrong("api.suggestion_channel_invalid"))?;
    Ok(Some(id.to_string()))
}

fn threshold(sent: &Value) -> Result<Option<i32>, Failure> {
    if sent.is_null() {
        return Ok(None);
    }
    let votes = whole_in(sent, &THRESHOLDS);
    let limits = [THRESHOLDS.start(), THRESHOLDS.end()].map(i32::to_string);
    let why = || {
        tf(
            "api.suggestion_threshold_invalid",
            &[&limits[0], &limits[1]],
        )
    };
    votes.map(Some).ok_or_else(|| Failure::wrong_saying(&why()))
}

/// The texts of a list; `None` when it isn't one, or holds something else.
fn texts(sent: &Value) -> Option<Vec<&str>> {
    sent.as_array()?.iter().map(Value::as_str).collect()
}

/// The names, each kept once whatever its capitals.
fn categories(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let names = texts(sent).ok_or_else(|| Failure::wrong("api.suggestion_categories_invalid"))?;
    let mut kept: Vec<String> = Vec::new();
    for name in names.into_iter().map(str::trim) {
        if length(name) > LONGEST_CATEGORY {
            let longest = LONGEST_CATEGORY.to_string();
            return Err(Failure::wrong_saying(&tf(
                "api.suggestion_category_too_long",
                &[&longest],
            )));
        }
        let lower = name.to_lowercase();
        if !name.is_empty() && kept.iter().all(|kept| kept.to_lowercase() != lower) {
            kept.push(name.to_string());
        }
    }
    if kept.len() > MOST_CATEGORIES {
        let most = MOST_CATEGORIES.to_string();
        return Err(Failure::wrong_saying(&tf(
            "api.suggestion_categories_too_many",
            &[&most],
        )));
    }
    Ok(Some(kept))
}

/// The roles who may suggest. `@everyone`, which has the identifier of the server, would
/// restrict nothing; the others are looked for when Discord told the server.
fn roles(
    sent: &Value,
    guild_id: &str,
    server: Option<&Server>,
) -> Result<Option<Vec<String>>, Failure> {
    let ids = texts(sent).filter(|ids| ids.iter().all(|id| is_discord_id(id)));
    let ids = ids.ok_or_else(|| Failure::wrong("api.suggestion_roles_invalid"))?;
    let mut kept: Vec<String> = Vec::new();
    for id in ids {
        if kept.iter().all(|kept| kept != id) {
            kept.push(id.to_string());
        }
    }
    if kept.len() > MOST_ROLES {
        let most = MOST_ROLES.to_string();
        return Err(Failure::wrong_saying(&tf(
            "api.suggestion_roles_too_many",
            &[&most],
        )));
    }
    let is_missing = |id: &String| {
        id == guild_id
            || server.is_some_and(|server| server.roles.iter().all(|role| role.id != *id))
    };
    if kept.iter().any(is_missing) {
        return Err(Failure::wrong("api.suggestion_role_missing"));
    }
    Ok(Some(kept))
}

/// The settings sent, the others left as they are. The first wrong one, in this order,
/// is the one told.
pub(super) fn changes_in(
    sent: &Value,
    guild_id: &str,
    server: Option<&Server>,
) -> Result<config::ActiveModel, Failure> {
    let switch = |name: &str| {
        let why = || Failure::wrong_saying(&tf("api.suggestion_not_a_switch", &[name]));
        set_if_sent(sent, name, |sent| sent.as_bool().ok_or_else(why))
    };
    let number = |name: &str, most: i32, label: &str| {
        let why = || {
            let label = t(label);
            Failure::wrong_saying(&tf(
                "api.reputation_number_invalid",
                &[&label, "0", &most.to_string()],
            ))
        };
        set_if_sent(sent, name, |sent| {
            whole_in(sent, &(0..=most)).ok_or_else(why)
        })
    };
    Ok(config::ActiveModel {
        require_comment: switch("requireComment")?,
        vote_while_approved: switch("voteWhileApproved")?,
        notify_author: switch("notifyAuthor")?,
        create_thread: switch("createThread")?,
        pin_at_threshold: switch("pinAtThreshold")?,
        show_voters: switch("showVoters")?,
        voters_for_moderators: switch("votersForModerators")?,
        cooldown_minutes: number(
            "cooldownMinutes",
            LONGEST_COOLDOWN,
            "api.suggestion_cooldown",
        )?,
        min_account_age_days: number(
            "minAccountAgeDays",
            LONGEST_AGE,
            "api.reputation_account_age",
        )?,
        min_member_days: number("minMemberDays", LONGEST_AGE, "api.reputation_member_age")?,
        reward_xp: number("rewardXp", MOST_XP, "api.suggestion_reward_xp")?,
        reward_coins: number("rewardCoins", MOST_COINS, "api.suggestion_reward_coins")?,
        vote_threshold: set_if_sent(sent, "voteThreshold", threshold)?,
        categories: set_if_sent(sent, "categories", categories)?,
        allowed_role_ids: set_if_sent(sent, "allowedRoleIds", |sent| {
            roles(sent, guild_id, server)
        })?,
        ..Default::default()
    })
}
