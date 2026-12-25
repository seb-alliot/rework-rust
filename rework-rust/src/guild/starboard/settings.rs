//! The settings of the starboard as the bot reads them: a damaged value counts
//! as none rather than as an error.
use runique::prelude::HashSet;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value, json};

use base::common::writing::format::is_discord_id;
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
fn thresholds(saved: &Value) -> Map<String, Value> {
    let read = || {
        let saved = saved
            .as_object()
            .filter(|saved| saved.len() <= MOST_CHANNELS)?;
        saved
            .iter()
            .map(|(channel_id, threshold)| {
                let threshold = whole_number_up_to(threshold, LARGEST_THRESHOLD)?;
                is_discord_id(channel_id).then(|| (channel_id.clone(), json!(threshold)))
            })
            .collect::<Option<Map<_, _>>>()
    };
    read().unwrap_or_default()
}

/// The roles given from a number of messages on, the lowest first; none when
/// one of them is wrong or comes twice.
pub fn tiers(saved: &Value) -> Vec<(i64, String)> {
    let read = || {
        let saved = saved.as_array().filter(|saved| saved.len() <= MOST_TIERS)?;
        let mut tiers = saved
            .iter()
            .map(|tier| {
                let threshold = whole_number_up_to(tier.get("threshold")?, LARGEST_TIER)?;
                let role_id = tier.get("roleId")?.as_str()?.trim();
                is_discord_id(role_id).then(|| (threshold, role_id.to_string()))
            })
            .collect::<Option<Vec<_>>>()?;
        let thresholds: HashSet<i64> = tiers.iter().map(|(threshold, _)| *threshold).collect();
        let roles: HashSet<&str> = tiers.iter().map(|(_, role_id)| role_id.as_str()).collect();
        if thresholds.len() != tiers.len() || roles.len() != tiers.len() {
            return None;
        }
        tiers.sort_by_key(|(threshold, _)| *threshold);
        Some(tiers)
    };
    read().unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTier<'a> {
    pub threshold: i64,
    pub role_id: &'a str,
}

/// The settings, the usual ones for a server that never saved any.
pub fn settings_as_json(saved: Option<&Model>, tiers: &[(i64, String)]) -> Value {
    let Some(saved) = saved else {
        return json!({
            "channelId": null,
            "upvoteEmojis": ["👍"],
            "downvoteEmojis": ["👎"],
            "threshold": 5,
            "countEmbedReactions": true,
            "autoReactEmbed": true,
            "autoReactChannels": [],
            "watchedChannels": [],
            "ignoredChannels": [],
            "allowBots": false,
            "ignoreAuthorVotes": true,
            "embedColor": "#F5C518",
            "removeBelowThreshold": true,
            "maxMessageAgeDays": 0,
            "channelThresholds": {},
            "blockedUserIds": [],
            "rewardXp": 0,
            "rewardCoins": 0,
            "tiers": [],
            "notifyAuthor": false,
        });
    };
    let list = |saved: &Option<Vec<String>>| json!(saved.as_deref().unwrap_or_default());
    let tiers: Vec<_> = tiers
        .iter()
        .map(|(threshold, role_id)| ListedTier {
            threshold: *threshold,
            role_id,
        })
        .collect();
    json!({
        "channelId": saved.channel_id,
        "upvoteEmojis": list(&saved.upvote_emojis),
        "downvoteEmojis": list(&saved.downvote_emojis),
        "threshold": saved.threshold,
        "countEmbedReactions": saved.count_embed_reactions,
        "autoReactEmbed": saved.auto_react_embed,
        "autoReactChannels": list(&saved.auto_react_channels),
        "watchedChannels": list(&saved.watched_channels),
        "ignoredChannels": list(&saved.ignored_channels),
        "allowBots": saved.allow_bots,
        "ignoreAuthorVotes": saved.ignore_author_votes,
        "embedColor": saved.embed_color,
        "removeBelowThreshold": saved.remove_below_threshold,
        "maxMessageAgeDays": saved.max_message_age_days,
        "channelThresholds": thresholds(&saved.channel_thresholds),
        "blockedUserIds": list(&saved.blocked_user_ids),
        "rewardXp": saved.reward_xp,
        "rewardCoins": saved.reward_coins,
        "tiers": tiers,
        "notifyAuthor": saved.notify_author,
    })
}
