//! What the bot answers about the news.
use runique::prelude::*;

/// One of `/news`, the latest first.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub id: String,
    /// The server whose news these are: the one of the network, if any.
    pub guild_id: String,
    pub title: String,
    pub content: String,
    pub summary: Option<String>,
    pub image_url: Option<String>,
    pub category: String,
    pub subcategory: Option<String>,
    pub published: bool,
    pub published_at: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
}

/// One of `/news/category-configs`: the channel a category is announced in.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryChannel {
    pub id: String,
    pub category: String,
    pub subcategory: Option<String>,
    pub channel_id: String,
}

/// A text the bot may have left empty.
pub fn filled(text: &Option<String>) -> Option<String> {
    text.clone().filter(|text| !text.is_empty())
}
