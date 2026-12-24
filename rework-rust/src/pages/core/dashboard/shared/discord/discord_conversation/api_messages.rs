//! The messages in the format of Discord's API.
use runique::prelude::{serde_json::Value, *};

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiMessage {
    pub id: String,
    #[serde(rename = "type")]
    pub(super) kind: u8,
    pub author: ApiUser,
    pub content: String,
    pub(super) timestamp: Option<DateTime<Utc>>,
    pub(super) edited_timestamp: Option<String>,
    pub(super) guild_id: Option<String>,
    pub(super) flags: u64,
    pub(super) member: Option<ApiMember>,
    pub embeds: Vec<ApiEmbed>,
    pub(super) attachments: Vec<ApiAttachment>,
    pub(super) components: Vec<Value>,
    pub(super) sticker_items: Vec<ApiSticker>,
    pub(super) reactions: Vec<ApiReaction>,
    pub(super) message_reference: Option<Value>,
    /// Absent when unknown, `null` when it was deleted.
    #[serde(deserialize_with = "present")]
    pub(super) referenced_message: Option<Option<Box<ApiMessage>>>,
    pub(super) interaction: Option<ApiInteraction>,
}

/// Tells a `null` from a missing field.
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: runique::serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub(super) avatar: Option<String>,
    pub(super) discriminator: Option<String>,
    pub(super) bot: bool,
    pub(super) public_flags: Option<u64>,
    pub(super) flags: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiMember {
    pub(super) nick: Option<String>,
    pub(super) avatar: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub(super) url: Option<String>,
    pub(super) color: Option<u32>,
    pub(super) timestamp: Option<DateTime<Utc>>,
    pub(super) author: Option<ApiEmbedAuthor>,
    pub(super) footer: Option<ApiEmbedFooter>,
    pub(super) fields: Vec<ApiField>,
    pub(super) image: Option<ApiImage>,
    pub(super) thumbnail: Option<ApiImage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiEmbedAuthor {
    pub(super) name: String,
    pub(super) url: Option<String>,
    pub(super) icon_url: Option<String>,
    pub(super) proxy_icon_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiEmbedFooter {
    pub(super) text: String,
    pub(super) icon_url: Option<String>,
    pub(super) proxy_icon_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiField {
    pub(super) name: String,
    pub(super) value: String,
    pub(super) inline: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiImage {
    pub(super) url: String,
    pub(super) proxy_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiAttachment {
    pub(super) id: String,
    pub(super) filename: String,
    pub(super) description: Option<String>,
    pub(super) content_type: Option<String>,
    pub(super) size: Option<u64>,
    pub(super) url: String,
    pub(super) proxy_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiSticker {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) format_type: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiReaction {
    pub(super) count: i64,
    pub(super) emoji: ApiEmoji,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiEmoji {
    pub(super) id: Option<String>,
    pub(super) name: Option<String>,
    pub(super) animated: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ApiInteraction {
    pub(super) name: String,
    pub(super) user: ApiUser,
}
