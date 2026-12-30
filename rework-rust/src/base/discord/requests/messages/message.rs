//! A message to post, or to write over one.
use runique::prelude::{
    Serialize,
    serde_json::{self, Value},
};

use super::{
    super::attached_files::{Announced, AttachedFile},
    IS_CONTAINERS, checked_id,
    components::Component,
    embed::Embed,
    mentions::{Allowed, Mentions},
    unwritable,
};
use crate::DiscordError;

/// What isn't said keeps Discord's own value; in a message written over
/// another, it stays as it was.
#[derive(Default)]
pub struct Message {
    pub content: Option<String>,
    pub embeds: Vec<Embed>,
    /// `Some` of nothing takes away those of the message written over.
    pub components: Option<Vec<Component>>,
    pub mentions: Mentions,
    pub files: Vec<AttachedFile>,
    /// The files a message written over keeps, by identifier; all when `None`.
    pub kept_files: Option<Vec<String>>,
    pub reply_to: Option<Reply>,
    /// Posted with its embeds as they are, instead of containers. Over a message made of
    /// containers, Discord refuses it.
    pub keeps_embeds: bool,
}

/// The message answered to.
#[derive(Clone, Serialize)]
pub struct Reply {
    pub message_id: String,
    /// Whether the answer is refused once that message is gone, or posted alone.
    #[serde(rename = "fail_if_not_exists")]
    pub must_exist: bool,
}

/// As Discord takes one.
#[derive(Serialize)]
struct Written<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<&'a str>,
    #[serde(skip_serializing_if = "<[Embed]>::is_empty")]
    embeds: &'a [Embed],
    #[serde(skip_serializing_if = "Option::is_none")]
    components: Option<&'a [Component]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    flags: Option<u64>,
    allowed_mentions: Allowed<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attachments: Option<Vec<Announced>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message_reference: Option<&'a Reply>,
}

impl Message {
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            ..Self::default()
        }
    }

    pub fn embed(embed: Embed) -> Self {
        Self {
            embeds: vec![embed],
            ..Self::default()
        }
    }

    /// Made of components alone, in Discord's newer way: containers, texts.
    pub fn components(components: Vec<Component>) -> Self {
        Self {
            components: Some(components),
            ..Self::default()
        }
    }

    pub fn with_components(mut self, components: Vec<Component>) -> Self {
        self.components = Some(components);
        self
    }

    pub fn notifying(mut self, mentions: Mentions) -> Self {
        self.mentions = mentions;
        self
    }

    pub(super) fn is_only_text(&self) -> bool {
        self.content.is_some() && self.embeds.is_empty()
    }

    /// Before its embeds become containers.
    pub(crate) fn written(&self) -> Result<Value, DiscordError> {
        if let Some(reply) = &self.reply_to {
            checked_id(&reply.message_id)?;
        }
        let components = self.components.as_deref();
        let is_containers =
            components.is_some_and(|all| all.iter().any(Component::is_of_containers));
        let written = Written {
            content: self.content.as_deref(),
            embeds: &self.embeds,
            components,
            flags: is_containers.then_some(IS_CONTAINERS),
            allowed_mentions: self.mentions.allowed(),
            attachments: self.announced_files(),
            message_reference: self.reply_to.as_ref(),
        };
        serde_json::to_value(written).map_err(unwritable)
    }

    fn announced_files(&self) -> Option<Vec<Announced>> {
        if self.files.is_empty() && self.kept_files.is_none() {
            return None;
        }
        let kept = self.kept_files.iter().flatten().cloned();
        let added = (0..self.files.len()).map(|place| place.to_string());
        Some(kept.chain(added).map(|id| Announced { id }).collect())
    }
}
