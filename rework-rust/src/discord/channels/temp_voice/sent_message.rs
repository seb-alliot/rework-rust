//! A message of the bot that asks something, kept to be written over once it is settled.
use runique::prelude::tracing;
use twilight_model::channel::message::MessageFlags;

use base_discord::requests::messages::{Embed, Message, components::Component, edit, remove};

use crate::{clicks::asked::Asked, sub_panels::notice};

#[derive(Clone)]
pub struct SentMessage {
    /// Its channel, or the private conversation it is in.
    pub channel_id: String,
    pub message_id: String,
    /// Discord never lets embeds take the place of containers, nor the other way round.
    pub keeps_embeds: bool,
}

impl SentMessage {
    /// The one whose button or menu was used.
    pub fn clicked(asked: &Asked<'_>) -> Option<Self> {
        let message = asked.message?;
        let is_containers = message
            .flags
            .is_some_and(|flags| flags.contains(MessageFlags::IS_COMPONENTS_V2));
        Some(Self {
            channel_id: message.channel_id.to_string(),
            message_id: message.id.to_string(),
            keeps_embeds: !is_containers,
        })
    }

    /// Removed by hand, or in a conversation closed since: nothing depends on it.
    pub async fn write(&self, embed: Embed, rows: Vec<Component>) {
        let message = Message {
            embeds: vec![embed],
            components: Some(rows),
            keeps_embeds: self.keeps_embeds,
            ..Message::default()
        };
        if let Err(error) = edit(&self.channel_id, &self.message_id, &message).await {
            let channel_id = &self.channel_id;
            tracing::debug!(%error, channel_id, "message du salon vocal non réécrit");
        }
    }

    /// Leaves only `text`, and nothing to click.
    pub async fn close(&self, text: String) {
        self.write(notice(text), Vec::new()).await;
    }

    pub async fn remove(&self) {
        const NO_REASON: &str = "";

        if let Err(error) = remove(&self.channel_id, &self.message_id, NO_REASON).await {
            let channel_id = &self.channel_id;
            tracing::debug!(%error, channel_id, "message du salon vocal non supprimé");
        }
    }
}
