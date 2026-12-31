//! The settings of a server as the bot reads them at every reaction. They stay in Redis
//! under the key and in the shape of the TypeScript bot, which reads them there too.
use runique::prelude::{serde_json::Value, *};

use crate::configuration::settings;
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{keep, kept_as};
use base_writing::sent_values::Filled;
use entities_progression::starboard_config::{Entity, Model};
use guild_reputation::formulaires::emoji_key;

/// A save of the dashboard forgets them at once: this only covers what it missed.
const KEPT_SECONDS: u64 = 300;
const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<Option<KeptSettings>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Most servers never saved any: that is kept too.
#[derive(Serialize, Deserialize)]
struct Kept {
    config: Option<KeptSettings>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptSettings {
    guild_id: String,
    enabled: bool,
    channel_id: Option<String>,
    /// Plain emojis, or identifiers of a server's own.
    pub(crate) upvote_emojis: Vec<String>,
    pub(crate) downvote_emojis: Vec<String>,
    threshold: i32,
    pub count_embed_reactions: bool,
    pub(crate) auto_react_embed: bool,
    pub auto_react_channels: Vec<String>,
    watched_channels: Vec<String>,
    ignored_channels: Vec<String>,
    pub allow_bots: bool,
    pub(crate) ignore_author_votes: bool,
    pub(crate) embed_color: String,
    pub(crate) remove_below_threshold: bool,
    pub(crate) max_message_age_days: i32,
    channel_thresholds: Value,
    pub(crate) blocked_user_ids: Vec<String>,
    pub(crate) reward_xp: i32,
    pub(crate) reward_coins: i32,
    pub(crate) tiers: Value,
    pub(crate) notify_author: bool,
}

impl From<Model> for KeptSettings {
    fn from(saved: Model) -> Self {
        Self {
            guild_id: saved.guild_id,
            enabled: saved.enabled,
            channel_id: saved.channel_id,
            upvote_emojis: saved.upvote_emojis.unwrap_or_default(),
            downvote_emojis: saved.downvote_emojis.unwrap_or_default(),
            threshold: saved.threshold,
            count_embed_reactions: saved.count_embed_reactions,
            auto_react_embed: saved.auto_react_embed,
            auto_react_channels: saved.auto_react_channels.unwrap_or_default(),
            watched_channels: saved.watched_channels.unwrap_or_default(),
            ignored_channels: saved.ignored_channels.unwrap_or_default(),
            allow_bots: saved.allow_bots,
            ignore_author_votes: saved.ignore_author_votes,
            embed_color: saved.embed_color,
            remove_below_threshold: saved.remove_below_threshold,
            max_message_age_days: saved.max_message_age_days,
            channel_thresholds: saved.channel_thresholds,
            blocked_user_ids: saved.blocked_user_ids.unwrap_or_default(),
            reward_xp: saved.reward_xp,
            reward_coins: saved.reward_coins,
            tiers: saved.tiers,
            notify_author: saved.notify_author,
        }
    }
}

impl KeptSettings {
    /// `None` when the starboard is off, or was never set up.
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let key = format!("guild:{guild_id}:starboard");
        let kept = match kept_as::<Kept>(engine, &key).await {
            Some(kept) => kept,
            None => {
                let saved = search!(Entity => GuildId eq guild_id)
                    .first(&engine.db)
                    .await?;
                let read = Kept {
                    config: saved.map(Self::from),
                };
                keep(engine, &key, &read, KEPT_SECONDS).await;
                read
            }
        };
        Ok(kept.config.filter(|settings| settings.enabled))
    }

    /// The same up to five seconds late: for what every message and reaction asks.
    pub async fn lately(engine: &AEngine, guild_id: &str) -> Result<Arc<Option<Self>>, DbErr> {
        KNOWN.recent(guild_id, Self::read(engine, guild_id)).await
    }

    /// The channel the messages are shown in: without one, nothing is ever shown.
    pub fn board_id(&self) -> Option<&str> {
        self.channel_id.filled()
    }

    /// `emoji` is a plain one, or the identifier of a server's own.
    pub fn is_vote(&self, emoji: &str) -> bool {
        self.is_for(emoji) || self.is_against(emoji)
    }

    pub(crate) fn is_for(&self, emoji: &str) -> bool {
        is_among(&self.upvote_emojis, emoji)
    }

    pub(crate) fn is_against(&self, emoji: &str) -> bool {
        is_among(&self.downvote_emojis, emoji)
    }

    /// Whether some channels are told apart from the others.
    pub fn sorts_channels(&self) -> bool {
        !self.ignored_channels.is_empty() || !self.watched_channels.is_empty()
    }

    /// Whether the votes of a channel count. A thread follows its channel too, `parent_id`.
    pub fn watches(&self, channel_id: &str, parent_id: Option<&str>) -> bool {
        let names_it = |channels: &[String]| {
            let mut ids = channels.iter().map(String::as_str);
            ids.any(|id| id == channel_id || Some(id) == parent_id)
        };
        !names_it(&self.ignored_channels)
            && (self.watched_channels.is_empty() || names_it(&self.watched_channels))
    }

    /// The score that shows a message of the channel: its own, else the one of the channel
    /// it is a thread of, else the one of the server.
    pub(crate) fn threshold_in(&self, channel_id: &str, parent_id: Option<&str>) -> i64 {
        let of_channels = settings::thresholds(&self.channel_thresholds);
        let own = of_channels.get(channel_id);
        let own = own.or_else(|| parent_id.and_then(|id| of_channels.get(id)));
        Ord::max(1, own.copied().unwrap_or(i64::from(self.threshold)))
    }
}

fn is_among(emojis: &[String], emoji: &str) -> bool {
    !emoji.is_empty() && emojis.iter().any(|known| emoji_key(known) == emoji)
}
