//! The settings of the starboard as sent, read and checked.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use base_database::db::set_if_sent;
use base_web::response::Failure;
use base_writing::{
    format::{is_discord_id, is_hex_color},
    sent_values::whole_in,
};
use entities_progression::starboard_config::ActiveModel;
use form_shared::role_tier_lines::MOST_TIERS;
use guild_reputation::formulaires::emoji_key;

const THRESHOLDS: RangeInclusive<i32> = 1..=1000;
const TIERS: RangeInclusive<i32> = 1..=100_000;
const AGES: RangeInclusive<i32> = 0..=365;
const XP: RangeInclusive<i32> = 0..=5000;
const COINS: RangeInclusive<i32> = 0..=100_000;
const MOST_EMOJIS: usize = 10;
/// In code points: longer is a text pasted by mistake.
const LONGEST_EMOJI: usize = 8;
const MOST_CHANNELS: usize = 100;
const MOST_THRESHOLDS: usize = 25;
const MOST_EXCLUDED: usize = 100;

pub(super) fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses for the reason `key`, which names the most there can be.
fn too_many(key: &str, most: usize) -> Failure {
    bad_request(&tf(key, &[&most.to_string()]))
}

/// A whole number within `limits`; `key` is told with `named`, if any, and the limits.
fn number(
    sent: &Value,
    limits: &RangeInclusive<i32>,
    key: &str,
    named: Option<&str>,
) -> Result<i32, Failure> {
    whole_in(sent, limits).ok_or_else(|| {
        let named = named.map(|named| t(named).into_owned());
        let limits = [limits.start(), limits.end()].map(i32::to_string);
        let told: Vec<&str> = named.iter().chain(&limits).map(String::as_str).collect();
        bad_request(&tf(key, told.as_slice()))
    })
}

fn channel(sent: &Value) -> Result<Option<String>, Failure> {
    if sent.is_null() {
        return Ok(None);
    }
    let id = sent.as_str().map(str::trim).filter(|id| is_discord_id(id));
    let id = id.ok_or_else(|| bad_request(&t("api.starboard_channel_invalid")))?;
    Ok(Some(id.to_string()))
}

fn color(sent: &Value) -> Result<String, Failure> {
    let color = sent.as_str().map(str::trim);
    let color = color.filter(|color| is_hex_color(color));
    let color = color.ok_or_else(|| bad_request(&t("api.starboard_color_invalid")))?;
    Ok(color.to_ascii_uppercase())
}

/// The texts of a list as `read` takes them, each once and none empty; `None` when it
/// isn't one, or holds something else.
fn texts(sent: &Value, read: impl Fn(&str) -> &str) -> Option<Vec<String>> {
    let sent: Vec<&str> = sent
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<_>>()?;
    let mut kept: Vec<String> = Vec::new();
    for text in sent.into_iter().map(read) {
        if !text.is_empty() && kept.iter().all(|kept| kept != text) {
            kept.push(text.to_string());
        }
    }
    Some(kept)
}

/// The emojis that vote: the identifier alone for one of the server's own, whose name may
/// change.
fn emojis(field: &str, sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let refused = |key: &str| bad_request(&tf(key, &[field]));
    let keys = texts(sent, emoji_key).ok_or_else(|| refused("api.starboard_list_invalid"))?;
    if keys.len() > MOST_EMOJIS {
        let most = MOST_EMOJIS.to_string();
        return Err(bad_request(&tf(
            "api.starboard_emojis_too_many",
            &[field, &most],
        )));
    }
    let is_emoji = |key: &String| is_discord_id(key) || key.chars().count() <= LONGEST_EMOJI;
    if !keys.iter().all(is_emoji) {
        return Err(refused("api.starboard_emoji_invalid"));
    }
    Ok(Some(keys))
}

fn channels(field: &str, sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let refused = |key: &str| bad_request(&tf(key, &[field]));
    let ids = texts(sent, str::trim).ok_or_else(|| refused("api.starboard_list_invalid"))?;
    if ids.len() > MOST_CHANNELS {
        let most = MOST_CHANNELS.to_string();
        return Err(bad_request(&tf(
            "api.starboard_channels_too_many",
            &[field, &most],
        )));
    }
    if !ids.iter().all(|id| is_discord_id(id)) {
        return Err(refused("api.starboard_channel_id_invalid"));
    }
    Ok(Some(ids))
}

/// The roles given from a number of messages on, the lowest first.
fn tiers(sent: &Value) -> Result<Value, Failure> {
    let sent = sent.as_array();
    let sent = sent.ok_or_else(|| bad_request(&t("api.reputation_tiers_not_list")))?;
    if sent.len() > MOST_TIERS {
        return Err(too_many("api.reputation_tiers_too_many", MOST_TIERS));
    }
    let mut tiers: Vec<(i32, &str)> = Vec::with_capacity(sent.len());
    for tier in sent {
        let why = "api.starboard_tier_threshold_invalid";
        let threshold = number(&tier["threshold"], &TIERS, why, None)?;
        let role_id = tier["roleId"].as_str().map(str::trim);
        let role_id = role_id.filter(|id| is_discord_id(id));
        let role_id = role_id.ok_or_else(|| bad_request(&t("api.starboard_tier_role_invalid")))?;
        tiers.push((threshold, role_id));
    }
    let thresholds: HashSet<i32> = tiers.iter().map(|(threshold, _)| *threshold).collect();
    if thresholds.len() < tiers.len() {
        return Err(bad_request(&t("api.starboard_tier_threshold_twice")));
    }
    let roles: HashSet<&str> = tiers.iter().map(|(_, role_id)| *role_id).collect();
    if roles.len() < tiers.len() {
        return Err(bad_request(&t("api.starboard_tier_role_twice")));
    }
    tiers.sort_by_key(|(threshold, _)| *threshold);
    let tiers = tiers.into_iter();
    let written = tiers.map(|(threshold, role)| json!({ "threshold": threshold, "roleId": role }));
    Ok(Value::Array(written.collect()))
}

/// The channels with a threshold of their own.
fn own_thresholds(sent: &Value) -> Result<Value, Failure> {
    let sent = sent.as_object();
    let sent = sent.ok_or_else(|| bad_request(&t("api.starboard_thresholds_invalid")))?;
    if sent.len() > MOST_THRESHOLDS {
        return Err(too_many(
            "api.starboard_thresholds_too_many",
            MOST_THRESHOLDS,
        ));
    }
    let read = sent.iter().map(|(channel_id, threshold)| {
        if !is_discord_id(channel_id) {
            return Err(bad_request(&t("api.starboard_threshold_channel_invalid")));
        }
        let why = "api.starboard_own_threshold_invalid";
        let threshold = number(threshold, &THRESHOLDS, why, None)?;
        Ok((channel_id.clone(), json!(threshold)))
    });
    Ok(Value::Object(read.collect::<Result<_, Failure>>()?))
}

/// The members whose messages never get there.
fn excluded(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let refused = || bad_request(&t("api.starboard_excluded_invalid"));
    let is_wrong = |id: &Value| !id.as_str().is_some_and(is_discord_id);
    if sent.as_array().is_none_or(|ids| ids.iter().any(is_wrong)) {
        return Err(refused());
    }
    let ids = texts(sent, |id| id).ok_or_else(refused)?;
    if ids.len() > MOST_EXCLUDED {
        return Err(too_many("api.starboard_excluded_too_many", MOST_EXCLUDED));
    }
    Ok(Some(ids))
}

/// The settings sent, the others left as they are. The first wrong one, in this order,
/// is the one told.
pub(super) fn changes_in(sent: &Value) -> Result<ActiveModel, Failure> {
    let switch = |name: &str| {
        let why = || bad_request(&tf("api.suggestion_not_a_switch", &[name]));
        set_if_sent(sent, name, |sent| sent.as_bool().ok_or_else(why))
    };
    let emojis = |name: &str| set_if_sent(sent, name, |sent| emojis(name, sent));
    let channels = |name: &str| set_if_sent(sent, name, |sent| channels(name, sent));
    let reward = |name: &str, limits: &RangeInclusive<i32>, named: &str| {
        let why = "api.reputation_number_invalid";
        set_if_sent(sent, name, |sent| number(sent, limits, why, Some(named)))
    };
    let votes_up = |sent: &Value| {
        // Without one, no vote would count and nothing would say so.
        match self::emojis("upvoteEmojis", sent)? {
            Some(up) if up.is_empty() => Err(bad_request(&t("api.starboard_emoji_missing"))),
            up => Ok(up),
        }
    };
    Ok(ActiveModel {
        count_embed_reactions: switch("countEmbedReactions")?,
        auto_react_embed: switch("autoReactEmbed")?,
        allow_bots: switch("allowBots")?,
        ignore_author_votes: switch("ignoreAuthorVotes")?,
        remove_below_threshold: switch("removeBelowThreshold")?,
        notify_author: switch("notifyAuthor")?,
        channel_id: set_if_sent(sent, "channelId", channel)?,
        threshold: set_if_sent(sent, "threshold", |sent| {
            number(sent, &THRESHOLDS, "api.starboard_threshold_invalid", None)
        })?,
        embed_color: set_if_sent(sent, "embedColor", color)?,
        upvote_emojis: set_if_sent(sent, "upvoteEmojis", votes_up)?,
        downvote_emojis: emojis("downvoteEmojis")?,
        auto_react_channels: channels("autoReactChannels")?,
        watched_channels: channels("watchedChannels")?,
        ignored_channels: channels("ignoredChannels")?,
        max_message_age_days: set_if_sent(sent, "maxMessageAgeDays", |sent| {
            number(sent, &AGES, "api.starboard_age_invalid", None)
        })?,
        reward_xp: reward("rewardXp", &XP, "api.suggestion_reward_xp")?,
        reward_coins: reward("rewardCoins", &COINS, "api.suggestion_reward_coins")?,
        tiers: set_if_sent(sent, "tiers", tiers)?,
        channel_thresholds: set_if_sent(sent, "channelThresholds", own_thresholds)?,
        blocked_user_ids: set_if_sent(sent, "blockedUserIds", excluded)?,
        ..Default::default()
    })
}
