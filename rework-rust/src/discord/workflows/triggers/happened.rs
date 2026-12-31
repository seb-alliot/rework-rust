//! What an event carries, read as the ports of a trigger give it. What an event doesn't say
//! is an empty text or zero: a graph written before a value existed still runs.
// Bot: workflowService.ts, the first functions of `buildTriggerOutputs`.
use runique::prelude::{Utc, serde_json::Value, tracing};

use crate::{effects::Around, reading};
use base_discord::{requests::messages, server_content::server};
use guild_workflows::{
    graph::catalog::{Family, label_of},
    values::{ChannelValue, MemberValue, MessageValue, RoleValue, as_number, as_text, number},
};

const MINUTE_MS: f64 = 60_000.0;

/// An event on a server.
pub struct Happened<'a> {
    pub around: &'a Around<'a>,
    /// What it carries, under the names of `KotboEventMap`.
    pub payload: &'a Value,
}

impl Happened<'_> {
    pub fn text(&self, key: &str) -> String {
        as_text(&self.payload[key])
    }

    /// The same in the words of `family`.
    pub fn label(&self, family: Family, key: &str) -> String {
        label_of(family, &self.text(key)).to_string()
    }

    pub fn number(&self, key: &str) -> Value {
        number(as_number(&self.payload[key]))
    }

    pub fn is(&self, key: &str) -> bool {
        self.payload[key] == true
    }

    /// The member whose identifier is under `key`, `None` once they left.
    pub async fn member(&self, key: &str) -> Option<MemberValue> {
        reading::member(self.around, self.payload[key].as_str()?).await
    }

    /// The same, but for a bot.
    pub async fn person(&self, key: &str) -> Option<MemberValue> {
        self.member(key).await.filter(|member| !member.is_bot)
    }

    /// The member, or what is still known of who left: a ticket is often closed after its
    /// author is gone, and who is banned is gone before it is told.
    pub async fn member_or_departed(&self, key: &str, tag_key: &str) -> MemberValue {
        if let Some(member) = self.member(key).await {
            return member;
        }
        let id = self.text(key);
        let tag = Some(self.text(tag_key)).filter(|tag| !tag.is_empty());
        let tag = tag.unwrap_or_else(|| id.clone());
        departed(id, tag, false)
    }

    pub async fn channel(&self, key: &str) -> Option<ChannelValue> {
        reading::channel(self.around, self.payload[key].as_str()?).await
    }

    pub async fn role(&self, key: &str) -> Option<RoleValue> {
        reading::role(self.around, self.payload[key].as_str()?).await
    }

    /// The message named by `channelId` and `messageId`, read on Discord: a reaction only
    /// says which one it is. One that can't be read keeps its identifier, enough to answer it.
    pub async fn message_there(&self) -> MessageValue {
        let (channel_id, id) = (self.text("channelId"), self.text("messageId"));
        let is_named = !channel_id.is_empty() && !id.is_empty();
        let read = if is_named {
            let read = messages::read(&channel_id, &id).await;
            read.ok().flatten()
        } else {
            None
        };
        let (content, author_id, attachments) = read.map_or_else(Default::default, |posted| {
            (posted.content, posted.author.id, posted.attachments.len())
        });
        MessageValue {
            id,
            content,
            channel_id,
            author_id,
            attachment_count: i64::try_from(attachments).ok(),
        }
    }

    /// The message of the event, whose text is under `content_key` and author under
    /// `author_key`.
    pub fn message(&self, content_key: &str, author_key: &str) -> MessageValue {
        MessageValue {
            id: self.text("messageId"),
            content: self.text(content_key),
            channel_id: self.text("channelId"),
            author_id: self.text(author_key),
            attachment_count: Some(as_number(&self.payload["attachmentCount"]) as i64),
        }
    }

    /// The message the bot posted for the event, `None` when it posted none.
    pub async fn message_of_bot(&self) -> Option<MessageValue> {
        let id = self.payload["messageId"].as_str()?.to_string();
        let bot_id = server::bot_id().await;
        let bot_id = bot_id.inspect_err(|error| tracing::warn!(%error, "compte du bot illisible"));
        Some(MessageValue {
            id,
            content: self.text("content"),
            channel_id: self.text("channelId"),
            author_id: bot_id.unwrap_or_default(),
            attachment_count: Some(0),
        })
    }

    /// The whole minutes from the moment under `key` to the event, 0 when it isn't known.
    pub fn minutes_since(&self, key: &str) -> Value {
        let since = self.payload[key].as_f64().filter(|since| *since != 0.0);
        let minutes = since.map_or(0.0, |since| {
            let at = self.payload["timestamp"].as_f64();
            let at = at.unwrap_or_else(now_ms);
            ((at - since) / MINUTE_MS).floor().max(0.0)
        });
        number(minutes)
    }

    /// The minutes left until the moment under `key`, to the nearest.
    pub fn minutes_until(&self, key: &str) -> Value {
        let left = (as_number(&self.payload[key]) - now_ms()) / MINUTE_MS;
        number(rounded(left).max(0.0))
    }

    /// The whole minutes in the milliseconds under `key`.
    pub fn minutes_in(&self, key: &str) -> Value {
        let lasted = self.payload[key].as_f64().unwrap_or_default();
        number((lasted / MINUTE_MS).floor())
    }
}

/// Who left, as far as an event tells of them.
pub fn departed(id: String, tag: String, is_bot: bool) -> MemberValue {
    MemberValue {
        id,
        display_name: tag.clone(),
        tag,
        is_bot,
        role_ids: Vec::new(),
        account_created_at: None,
        joined_at: None,
        has_avatar: None,
        server_tag: None,
        has_server_tag: None,
        is_booster: None,
        is_admin: None,
        role_count: None,
    }
}

/// As JavaScript rounds: a half goes up.
pub fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

fn now_ms() -> f64 {
    Utc::now().timestamp_millis() as f64
}
