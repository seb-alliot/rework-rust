//! Where an automatic answer is sent: to the member, where they wrote, or in the channel
//! the staff chose, and to the staff's server when it is asked.
use runique::prelude::{ADb, tracing};

use super::{response::Answer, rules::RuleSettings};
use base_discord::{
    DiscordError,
    requests::messages::{self, Message, Reply},
    server_content::channels,
};
use guild_core::staff_server::{Alert, channel_for};

const CHANNEL: &str = "CHANNEL";
const SPECIFIC_CHANNEL: &str = "SPECIFIC_CHANNEL";

/// Who triggered the answer, and where.
pub struct Asked<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    /// `None` for what wasn't written in a channel.
    pub channel_id: Option<&'a str>,
    /// The message to reply to, when it is still there.
    pub message_id: Option<&'a str>,
    /// What a private message says of where it comes from.
    pub sent_from: &'a str,
}

/// Sends the answer where the rule says; what fails is only logged.
pub async fn send(db: &ADb, rule: &RuleSettings, answer: &Answer, asked: &Asked<'_>) {
    let guild_id = asked.guild_id;
    match place(rule, asked).await {
        Ok(Some(channel_id)) => {
            let is_reply = rule.response_destination == CHANNEL;
            let message_id = asked.message_id.filter(|_| is_reply);
            if let Err(error) = post(channel_id, message_id, answer).await {
                tracing::warn!(%error, guild_id, rule = %rule.id, "réponse automatique non envoyée");
            }
        }
        Ok(None) => {
            let told = messages::tell(asked.user_id, answer.message(), asked.sent_from).await;
            // One who takes no private messages wanted it so.
            if let Err(refusal) = told {
                tracing::debug!(%refusal, guild_id, rule = %rule.id, "réponse automatique non reçue en privé");
            }
        }
        // Sent to the member instead, it could show them what a channel hides.
        Err(error) => {
            tracing::warn!(%error, guild_id, rule = %rule.id, "salon de la réponse automatique illisible");
        }
    }
    if rule.relay_to_staff_server {
        relay(db, guild_id, answer).await;
    }
}

/// The channel to post in; `None` for a private message, which also stands for a chosen
/// channel that is gone or takes no messages.
async fn place<'a>(
    rule: &'a RuleSettings,
    asked: &Asked<'a>,
) -> Result<Option<&'a str>, DiscordError> {
    let chosen = rule.response_channel_id.as_deref();
    match (rule.response_destination.as_str(), chosen) {
        (CHANNEL, _) => Ok(asked.channel_id),
        (SPECIFIC_CHANNEL, Some(chosen)) if !chosen.is_empty() => {
            let found = channels::to_write_in(asked.guild_id, chosen).await?;
            Ok(found.map(|_| chosen))
        }
        _ => Ok(None),
    }
}

/// Replies to the message, or posts alone when Discord refuses the reply.
async fn post(
    channel_id: &str,
    message_id: Option<&str>,
    answer: &Answer,
) -> Result<(), DiscordError> {
    if let Some(message_id) = message_id {
        let reply = Message {
            reply_to: Some(Reply {
                message_id: message_id.to_string(),
                must_exist: false,
            }),
            ..answer.message()
        };
        match messages::post(channel_id, &reply).await {
            Err(DiscordError::Refused(_)) => {}
            replied => return replied.map(drop),
        }
    }
    messages::post(channel_id, &answer.message())
        .await
        .map(drop)
}

/// Copies the answer in the journal of the staff's own server.
async fn relay(db: &ADb, guild_id: &str, answer: &Answer) {
    let channel_id = match channel_for(db, guild_id, Alert::Journal).await {
        Ok(Some(channel_id)) => channel_id,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réponse automatique non copiée au serveur staff");
            return;
        }
    };
    if let Err(error) = messages::post(&channel_id, &answer.message()).await {
        tracing::warn!(%error, guild_id, "réponse automatique non copiée au serveur staff");
    }
}
