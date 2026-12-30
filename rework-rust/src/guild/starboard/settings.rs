//! The settings of the starboard as the bot reads them: a damaged value counts
//! as none rather than as an error.
use std::collections::BTreeMap;

use runique::prelude::HashSet;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

use base_writing::format::is_discord_id;
use entities_progression::starboard_config::Model;

const MOST_CHANNELS: usize = 25;
const LARGEST_THRESHOLD: i64 = 1000;
const MOST_TIERS: usize = 20;
const LARGEST_TIER: i64 = 100_000;

/// A whole number from 1 to `largest`.
fn whole_number_up_to(value: &Value, largest: i64) -> Option<i64> {
    let number = value.as_f64().filter(|number| number.fract() == 0.0)?;
    Some(number as i64).filter(|number| (1..=largest).contains(number))
}

/// The thresholds of the channels that have their own; none when one of them
/// is wrong.
pub(super) fn thresholds(saved: &Value) -> BTreeMap<&str, i64> {
    let read = || {
        let saved = saved
            .as_object()
            .filter(|saved| saved.len() <= MOST_CHANNELS)?;
        saved
            .iter()
            .map(|(channel_id, threshold)| {
                let threshold = whole_number_up_to(threshold, LARGEST_THRESHOLD)?;
                is_discord_id(channel_id).then_some((channel_id.as_str(), threshold))
            })
            .collect::<Option<BTreeMap<_, _>>>()
    };
    read().unwrap_or_default()
}

/// A role given from a number of messages on.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTier<'a> {
    pub threshold: i64,
    pub role_id: &'a str,
}

/// The roles given from a number of messages on, the lowest first; none when
/// one of them is wrong or comes twice.
pub fn tiers(saved: &Value) -> Vec<ListedTier<'_>> {
    let read = || {
        let saved = saved.as_array().filter(|saved| saved.len() <= MOST_TIERS)?;
        let mut tiers = saved
            .iter()
            .map(|tier| {
                let threshold = whole_number_up_to(tier.get("threshold")?, LARGEST_TIER)?;
                let role_id = tier.get("roleId")?.as_str()?.trim();
                is_discord_id(role_id).then_some(ListedTier { threshold, role_id })
            })
            .collect::<Option<Vec<_>>>()?;
        let thresholds: HashSet<i64> = tiers.iter().map(|tier| tier.threshold).collect();
        let roles: HashSet<&str> = tiers.iter().map(|tier| tier.role_id).collect();
        if thresholds.len() != tiers.len() || roles.len() != tiers.len() {
            return None;
        }
        tiers.sort_by_key(|tier| tier.threshold);
        Some(tiers)
    };
    read().unwrap_or_default()
}

/// The same as `guild_reputation::tier_roles` takes them.
pub(super) fn tier_roles(saved: &Value) -> Vec<(i32, String)> {
    tiers(saved)
        .into_iter()
        .map(|tier| (tier.threshold as i32, tier.role_id.to_string()))
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub channel_id: Option<&'a str>,
    pub upvote_emojis: Vec<&'a str>,
    pub downvote_emojis: Vec<&'a str>,
    pub threshold: i32,
    pub count_embed_reactions: bool,
    pub auto_react_embed: bool,
    pub auto_react_channels: Vec<&'a str>,
    pub watched_channels: Vec<&'a str>,
    pub ignored_channels: Vec<&'a str>,
    pub allow_bots: bool,
    pub ignore_author_votes: bool,
    pub embed_color: &'a str,
    pub remove_below_threshold: bool,
    pub max_message_age_days: i32,
    pub channel_thresholds: BTreeMap<&'a str, i64>,
    pub blocked_user_ids: Vec<&'a str>,
    pub reward_xp: i32,
    pub reward_coins: i32,
    pub tiers: &'a [ListedTier<'a>],
    pub notify_author: bool,
}

/// The settings of a server that never saved any.
fn usual_settings<'a>() -> ShownSettings<'a> {
    ShownSettings {
        channel_id: None,
        upvote_emojis: vec!["👍"],
        downvote_emojis: vec!["👎"],
        threshold: 5,
        count_embed_reactions: true,
        auto_react_embed: true,
        auto_react_channels: Vec::new(),
        watched_channels: Vec::new(),
        ignored_channels: Vec::new(),
        allow_bots: false,
        ignore_author_votes: true,
        embed_color: "#F5C518",
        remove_below_threshold: true,
        max_message_age_days: 0,
        channel_thresholds: BTreeMap::new(),
        blocked_user_ids: Vec::new(),
        reward_xp: 0,
        reward_coins: 0,
        tiers: &[],
        notify_author: false,
    }
}

fn listed(saved: &Option<Vec<String>>) -> Vec<&str> {
    saved.iter().flatten().map(String::as_str).collect()
}

/// The settings, the usual ones for a server that never saved any.
pub fn shown_settings<'a>(
    saved: Option<&'a Model>,
    tiers: &'a [ListedTier<'a>],
) -> ShownSettings<'a> {
    let Some(saved) = saved else {
        return usual_settings();
    };
    ShownSettings {
        channel_id: saved.channel_id.as_deref(),
        upvote_emojis: listed(&saved.upvote_emojis),
        downvote_emojis: listed(&saved.downvote_emojis),
        threshold: saved.threshold,
        count_embed_reactions: saved.count_embed_reactions,
        auto_react_embed: saved.auto_react_embed,
        auto_react_channels: listed(&saved.auto_react_channels),
        watched_channels: listed(&saved.watched_channels),
        ignored_channels: listed(&saved.ignored_channels),
        allow_bots: saved.allow_bots,
        ignore_author_votes: saved.ignore_author_votes,
        embed_color: &saved.embed_color,
        remove_below_threshold: saved.remove_below_threshold,
        max_message_age_days: saved.max_message_age_days,
        channel_thresholds: thresholds(&saved.channel_thresholds),
        blocked_user_ids: listed(&saved.blocked_user_ids),
        reward_xp: saved.reward_xp,
        reward_coins: saved.reward_coins,
        tiers,
        notify_author: saved.notify_author,
    }
}
