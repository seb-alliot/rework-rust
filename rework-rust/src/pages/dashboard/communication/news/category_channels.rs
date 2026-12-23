//! The channel each category is announced in, and its RSS feed.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::saved::{CategoryChannel, filled};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice},
    translated_texts::{number, text, text_with},
};

/// As `components/news/category_channels.html` takes them.
#[derive(Serialize)]
pub struct CategoryChannels {
    links_count: String,
    channels_count: String,
    channels: Vec<Choice>,
    writes: String,
    rows: Vec<Row>,
    may_edit: bool,
}

#[derive(Serialize)]
struct Row {
    category: String,
    subcategory: Option<String>,
    /// `#annonces`.
    channel: String,
    feed: String,
    delete: String,
}

impl CategoryChannels {
    /// `channels`: the ones the bot may write in, as Discord gives them;
    /// `feed`: the RSS feed of the server; `api`: where the articles are written.
    pub fn of(
        saved: &[CategoryChannel],
        channels: &[Json],
        may_edit: bool,
        feed: &str,
        api: &str,
    ) -> Self {
        let count = |count: usize| number(i64::try_from(count).unwrap_or(i64::MAX));
        let name_of = |id: &str| {
            let found = channels.iter().find(|channel| channel["id"] == id);
            let name = found.and_then(|channel| channel["name"].as_str());
            name.map_or_else(|| text("news_unknown_channel"), String::from)
        };
        let row = |saved: &CategoryChannel| {
            let subcategory = filled(&saved.subcategory);
            let under = subcategory
                .as_deref()
                .map(|name| format!("/{}", urlencoding::encode(name)))
                .unwrap_or_default();
            Row {
                category: saved.category.clone(),
                channel: format!("#{}", name_of(&saved.channel_id)),
                feed: format!("{feed}/{}{under}", urlencoding::encode(&saved.category)),
                delete: format!("DELETE {api}/category-configs/{}", saved.id),
                subcategory,
            }
        };
        Self {
            links_count: text_with("news_config_links_count", &[("n", &count(saved.len()))]),
            channels_count: text_with(
                "news_config_channels_count",
                &[("n", &count(channels.len()))],
            ),
            channels: channels.iter().map(form_choices::with_sign).collect(),
            writes: format!("POST {api}/category-configs"),
            rows: saved.iter().map(row).collect(),
            may_edit,
        }
    }
}
