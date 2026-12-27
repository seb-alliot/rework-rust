//! What the bot answers about the quests.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use serde::Deserializer;
use tools::writing::translated_texts::{number, text};

/// What `guild::quests` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) definitions: Vec<Quest>,
    pub(super) total_claimed: i64,
    #[serde(default)]
    pub(super) giveaways: Vec<Giveaway>,
    #[serde(default)]
    pub(super) items: Vec<Item>,
}

#[derive(Deserialize)]
pub(super) struct Giveaway {
    pub(super) id: String,
    pub(super) prize: String,
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) emoji: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Quest {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) emoji: String,
    pub(super) objective: String,
    pub(super) target: i64,
    pub(super) window_hours: i64,
    pub(super) repeatable: bool,
    pub(super) reward_coins: i64,
    pub(super) reward_xp: i64,
    pub(super) conditions: Option<Conditions>,
    /// Those this page knows how to show.
    #[serde(default, deserialize_with = "known_rewards")]
    pub(super) rewards: Vec<Reward>,
    pub(super) active_from: Option<DateTime<Utc>>,
    pub(super) active_until: Option<DateTime<Utc>>,
    pub(super) prerequisite_quest_id: Option<String>,
    pub(super) enabled: bool,
    #[serde(default)]
    pub(super) participants: i64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Conditions {
    pub(super) channel_ids: Vec<String>,
    pub(super) exclude_channel_ids: Vec<String>,
    pub(super) category_ids: Vec<String>,
    pub(super) role_ids: Vec<String>,
    pub(super) exclude_role_ids: Vec<String>,
    pub(super) min_length: Option<i64>,
    pub(super) keywords: Vec<String>,
    pub(super) require_attachment: bool,
    pub(super) require_link: bool,
    pub(super) require_mention: bool,
    pub(super) weekdays: Vec<u8>,
    pub(super) hour_from: Option<u8>,
    pub(super) hour_to: Option<u8>,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields(deserialize = "camelCase")
)]
pub(super) enum Reward {
    LevelXp {
        amount: i64,
    },
    Role {
        role_id: String,
        duration_hours: Option<i64>,
    },
    Item {
        item_id: String,
        quantity: Option<i64>,
    },
    GiveawayEntry {
        giveaway_id: String,
    },
    Message {
        #[serde(default)]
        content: String,
        channel_id: Option<String>,
    },
}

fn known_rewards<'de, D: Deserializer<'de>>(sent: D) -> Result<Vec<Reward>, D::Error> {
    let sent = Option::<Vec<Value>>::deserialize(sent)?;
    let rewards = sent.into_iter().flatten();
    Ok(rewards
        .filter_map(|reward| serde_json::from_value(reward).ok())
        .collect())
}

impl Reward {
    /// Its text; `None` for the experience, shown with its amount.
    pub(super) fn name(&self) -> Option<&'static str> {
        match self {
            Self::LevelXp { .. } => None,
            Self::Role { .. } => Some("quz_rew_type_role"),
            Self::Item { .. } => Some("quz_rew_type_item"),
            Self::GiveawayEntry { .. } => Some("quz_rew_type_giveaway"),
            Self::Message { .. } => Some("quz_rew_type_message"),
        }
    }
}

impl Quest {
    pub(super) fn reward_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.reward_coins > 0 {
            parts.push(format!("{} coins", number(self.reward_coins)));
        }
        if self.reward_xp > 0 {
            let xp = text("quz_rew_rpg_xp");
            parts.push(format!("{} {xp}", number(self.reward_xp)));
        }
        for reward in &self.rewards {
            parts.push(match (reward, reward.name()) {
                (Reward::LevelXp { amount }, _) => format!("{} XP", number(*amount)),
                (_, name) => name.map(text).unwrap_or_default(),
            });
        }
        if parts.is_empty() {
            "—".to_string()
        } else {
            parts.join(" · ")
        }
    }
}
