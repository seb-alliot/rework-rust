//! A message played in the channel of a game, and what the bot does of it. A refusal of
//! Discord never stops a game: a right is missing, or the message is gone.
use runique::{prelude::*, translation::Lang};
use twilight_model::channel::Message as Written;

use base_discord::requests::messages::{self, Mentions, Message, Reply};
use base_writing::format::is_script_space;
use guild_core::language::spoken_on;

/// How long the usual warnings stay.
pub const BRIEFLY: Duration = Duration::from_secs(3);
/// How long the warning of a mistake stays.
const FOR_A_MISTAKE: Duration = Duration::from_secs(4);

pub struct Played<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub channel_id: String,
    pub message: &'a Written,
    pub message_id: String,
    pub user_id: String,
    /// The author, as named in a message.
    pub user: String,
}

impl<'a> Played<'a> {
    pub fn new(engine: &'a AEngine, guild_id: &'a str, message: &'a Written) -> Self {
        let user_id = message.author.id.to_string();
        Self {
            engine,
            guild_id,
            channel_id: message.channel_id.to_string(),
            message,
            message_id: message.id.to_string(),
            user: format!("<@{user_id}>"),
            user_id,
        }
    }

    pub fn db(&self) -> &'a ADb {
        &self.engine.db
    }

    /// What is written, without the spaces around it.
    pub fn text(&self) -> &'a str {
        self.message.content.trim_matches(is_script_space)
    }

    pub async fn lang(&self) -> Lang {
        spoken_on(self.db(), self.guild_id).await
    }

    pub async fn react(&self, emoji: &str) {
        if let Err(error) = messages::react(&self.channel_id, &self.message_id, emoji).await {
            tracing::debug!(?error, guild_id = self.guild_id, "réaction du jeu refusée");
        }
    }

    /// Answers the message, whose author is notified.
    pub async fn reply(&self, message: Message) {
        let message = Message {
            reply_to: Some(Reply {
                message_id: self.message_id.clone(),
                must_exist: true,
            }),
            ..message.notifying(Mentions::AsWritten)
        };
        self.post(&message).await;
    }

    /// Writes in the channel, notifying the author when they are named.
    pub async fn say(&self, text: String) {
        self.post(&self.told(text)).await;
    }

    pub async fn remove(&self) {
        if let Err(error) = messages::remove(&self.channel_id, &self.message_id, "").await {
            tracing::debug!(%error, guild_id = self.guild_id, "message du jeu non supprimé");
        }
    }

    /// Writes in the channel, then removes it after `time`.
    pub async fn say_for(&self, time: Duration, text: String) {
        let Some(notice_id) = self.post(&self.told(text)).await else {
            return;
        };
        let channel_id = self.channel_id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(time).await;
            if let Err(error) = messages::remove(&channel_id, &notice_id, "").await {
                tracing::debug!(%error, channel_id, "avertissement du jeu non supprimé");
            }
        });
    }

    /// Takes the message away and tells its author why: the game goes on where it was.
    pub async fn refuse(&self, why: String) {
        self.remove().await;
        self.say_for(FOR_A_MISTAKE, why).await;
    }

    fn told(&self, text: String) -> Message {
        Message::text(text).notifying(Mentions::of_member(&self.user_id))
    }

    async fn post(&self, message: &Message) -> Option<String> {
        messages::post(&self.channel_id, message)
            .await
            .inspect_err(|error| {
                tracing::debug!(%error, guild_id = self.guild_id, "message du jeu refusé");
            })
            .ok()
    }
}
