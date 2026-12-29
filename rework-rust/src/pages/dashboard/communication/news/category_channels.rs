//! The channel each category is announced in, and its RSS feed.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::saved::{CategoryChannel, filled};
use tools::{
    forms::form_choices::{self, Choice},
    writing::translated_texts::{number, text, text_with},
};

/// As `components/news/category_channels.html` takes them.
#[derive(Serialize)]
pub struct CategoryChannels {
    links_count: String,
    channels_count: String,
    channels: Vec<Choice>,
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
    id: String,
}

impl CategoryChannels {
    /// `channels`: the ones the bot may write in, as Discord gives them;
    /// `feed`: the RSS feed of the server.
    pub fn of(saved: Vec<CategoryChannel>, channels: &[Json], may_edit: bool, feed: &str) -> Self {
        let count = |count: usize| number(i64::try_from(count).unwrap_or(i64::MAX));
        let name_of = |id: &str| {
            let found = channels.iter().find(|channel| channel["id"] == id);
            let name = found.and_then(|channel| channel["name"].as_str());
            name.map_or_else(|| text("news_unknown_channel"), String::from)
        };
        let row = |saved: CategoryChannel| {
            let subcategory = filled(saved.subcategory);
            let under = subcategory
                .as_deref()
                .map(|name| format!("/{}", runique::urlencoding::encode(name)))
                .unwrap_or_default();
            Row {
                channel: format!("#{}", name_of(&saved.channel_id)),
                feed: format!(
                    "{feed}/{}{under}",
                    runique::urlencoding::encode(&saved.category)
                ),
                category: saved.category,
                id: saved.id,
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
            rows: saved.into_iter().map(row).collect(),
            may_edit,
        }
    }
}
