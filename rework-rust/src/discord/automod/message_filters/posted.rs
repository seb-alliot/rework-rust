//! A message being judged, and what is done of it whatever the filter.
use runique::{
    prelude::{AEngine, Duration, serde_json, tokio, tracing},
    translation::Lang,
};
use twilight_model::{channel::Message as Written, gateway::payload::incoming::MessageCreate};

use base_bot::told::business_events::{self, BusinessEvent};
use base_discord::{
    requests::messages::{self, Message},
    server_content::server::{Member, Server},
};
use base_writing::sent_values::cut_text;
use guild_core::language;

/// How long the channel is told why a message is gone.
const NOTICE_STAYS: Duration = Duration::from_secs(6);
const LONGEST_MATCH: usize = 1000;

pub struct Posted<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub server: &'a Server,
    pub message: &'a MessageCreate,
    pub author: &'a Member,
    pub channel_id: &'a str,
}

impl Posted<'_> {
    pub async fn lang(&self) -> Lang {
        language::spoken_on(&self.engine.db, self.guild_id).await
    }

    /// Removes the message: one that stays doesn't stop the rest.
    pub async fn remove(&self) {
        let message_id = self.message.id.to_string();
        if let Err(error) = messages::remove(self.channel_id, &message_id, "").await {
            let channel_id = self.channel_id;
            tracing::warn!(%error, channel_id, message_id, "message filtré non supprimé");
        }
    }

    /// Says something in the channel, then takes it back.
    pub async fn say_for_a_moment(&self, notice: Message) {
        let channel_id = self.channel_id.to_string();
        let message_id = match messages::post(&channel_id, &notice).await {
            Ok(message_id) => message_id,
            Err(error) => {
                tracing::debug!(%error, channel_id, "avis d'AutoMod non posté");
                return;
            }
        };
        tokio::spawn(async move {
            tokio::time::sleep(NOTICE_STAYS).await;
            if let Err(error) = messages::remove(&channel_id, &message_id, "").await {
                tracing::debug!(%error, channel_id, "avis d'AutoMod non retiré");
            }
        });
    }

    /// Tells the automations. `action` is `DELETE`, `WARN`, `TIMEOUT` or `CENSOR`.
    pub fn announce(&self, rule: &str, action: &'static str) {
        let place = (self.guild_id, self.channel_id, self.author.id());
        announce(place, rule, &self.message.content, action);
    }
}

/// The same for the server, the channel and the member of `place`.
pub fn announce(
    (guild_id, channel_id, user_id): (&str, &str, &str),
    rule: &str,
    matched: &str,
    action: &'static str,
) {
    let matched = cut_text(matched, LONGEST_MATCH);
    let event = BusinessEvent::AutomodTriggered {
        user_id: user_id.to_string(),
        channel_id: channel_id.to_string(),
        rule: rule.to_string(),
        matched_content: (!matched.is_empty()).then(|| matched.to_string()),
        action,
    };
    business_events::announce(guild_id, &event);
}

/// Who wrote the message, as Discord describes a member everywhere else. `None` for a
/// webhook.
pub fn author_of(message: &Written) -> Option<Member> {
    let mut described = serde_json::to_value(message.member.as_ref()?).ok()?;
    let account = serde_json::to_value(&message.author).ok()?;
    described
        .as_object_mut()?
        .insert("user".to_string(), account);
    serde_json::from_value(described).ok()
}
