//! What the bot answers about the giveaways.
use runique::prelude::*;

use super::page_content::{Reward, Shown};
use crate::server::{Face, moment};
use pages_core::dashboard::shared::writing::{
    local_dates::DatedText,
    translated_texts::{text, text_with},
};

/// `/api/public/guilds/{guild_id}/giveaways[/{giveaway_id}]`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) enabled: bool,
    pub(super) guild_name: Option<String>,
    pub(super) guild_icon: Option<String>,
    pub(super) giveaways: Vec<Giveaway>,
    pub(super) giveaway: Option<Giveaway>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Status {
    Active,
    PendingValidation,
    Validated,
    #[serde(other)]
    Ended,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Giveaway {
    id: String,
    pub(super) prize: String,
    description: Option<String>,
    pub(super) status: Status,
    pub(super) ended: bool,
    need_validation: bool,
    winner_count: i64,
    pub(super) participant_count: i64,
    ends_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
    channel_id: Option<String>,
    channel_name: Option<String>,
    message_url: Option<String>,
    creator: Option<Person>,
    #[serde(default)]
    pub(super) winners: Vec<Person>,
    #[serde(default)]
    winners_pending: bool,
    rewards: Rewards,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Person {
    user_id: String,
    display_name: String,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rewards {
    coins: i64,
    xp: i64,
    item_name: Option<String>,
}

impl Status {
    fn label(self) -> String {
        text(match self {
            Self::Active => "giveaway_public_status_active",
            Self::PendingValidation => "giveaway_public_status_pending",
            Self::Validated => "giveaway_public_status_validated",
            Self::Ended => "giveaway_public_status_ended",
        })
    }

    /// The colors of the message on Discord.
    fn tone(self) -> &'static str {
        match self {
            Self::Active => "primary",
            Self::PendingValidation => "warning",
            Self::Validated => "success",
            Self::Ended => "danger",
        }
    }
}

impl Person {
    fn face(&self) -> Face {
        Face::of(
            &self.user_id,
            &self.display_name,
            self.avatar_url.as_deref(),
        )
    }
}

impl Rewards {
    pub(super) fn shown(&self) -> Vec<Reward> {
        let mut shown = Vec::new();
        for (count, icon, name) in [
            (self.coins, "coins", "giveaway_public_reward_coins"),
            (self.xp, "sparkles", "giveaway_public_reward_xp"),
        ] {
            if count > 0 {
                shown.push(Reward {
                    icon,
                    text: text_with(name, &[("count", &count.to_string())]),
                });
            }
        }
        if let Some(item) = self.item_name.as_deref().filter(|name| !name.is_empty()) {
            shown.push(Reward {
                icon: "package",
                text: text_with("giveaway_public_reward_item", &[("name", item)]),
            });
        }
        shown
    }
}

impl Giveaway {
    pub(super) fn shown(&self, list: &str) -> Shown {
        let counted = |name: &str, count: i64| text_with(name, &[("count", &count.to_string())]);
        let channel = self
            .channel_name
            .as_ref()
            .filter(|name| !name.is_empty())
            .or(self.channel_id.as_ref());
        Shown {
            href: format!("{list}/{}", self.id),
            prize: self.prize.clone(),
            description: self.description.clone().filter(|about| !about.is_empty()),
            status: self.status.label(),
            tone: self.status.tone(),
            is_active: self.status == Status::Active,
            until: self.ends_at.to_rfc3339(),
            ended: moment(&self.ends_at),
            participant_count: self.participant_count,
            participants: counted("giveaway_public_participants", self.participant_count),
            winner_count: self.winner_count,
            winner_slots: counted("giveaway_public_winner_slots", self.winner_count),
            channel: channel.cloned().unwrap_or_default(),
            message_url: self.message_url.clone(),
            rewards: self.rewards.shown(),
            needs_validation: self.need_validation,
            winners: self.winners.iter().map(Person::face).collect(),
            are_winners_pending: self.winners_pending,
            creator: self.creator.as_ref().map(Person::face),
            created: DatedText::of("giveaway_public_created_on", moment(&self.created_at)),
        }
    }
}
