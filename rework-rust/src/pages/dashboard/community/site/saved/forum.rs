//! The forum, and what the server offers it.
use runique::chrono::{DateTime, Utc};
use runique::prelude::Deserialize;

/// `GET …/forum`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumAnswer {
    pub categories: Vec<ForumCategory>,
    pub recent: Vec<ForumPost>,
    pub forum_channels: Vec<ForumChannel>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumCategory {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    /// `SITE`, or `MIRROR` of a Discord forum channel.
    pub mode: String,
    pub channel_id: Option<String>,
    pub write_role_ids: Vec<String>,
    pub staff_topics_only: bool,
    pub topic_count: i64,
    pub last_post_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumPost {
    pub id: String,
    pub author_name: String,
    pub content: String,
    /// `discord` or `site`.
    pub source: String,
    pub created_at: Option<DateTime<Utc>>,
    pub topic: ForumTopic,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ForumTopic {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub locked: bool,
    pub category: ForumTopicCategory,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ForumTopicCategory {
    pub name: String,
    pub slug: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumChannel {
    pub id: String,
    pub name: String,
    pub bot_can_manage: bool,
}

/// `GET …/catalog`: the roles and the channels of the server.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CatalogAnswer {
    pub roles: Vec<CatalogRole>,
    pub channels: Vec<CatalogChannel>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogChannel {
    pub id: String,
    pub name: String,
    pub bot_can_send: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CatalogRole {
    pub id: String,
    pub name: String,
    pub color: String,
}
