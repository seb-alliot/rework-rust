//! The articles of the rules, and the channel they are published in.
use runique::prelude::*;

use pages_core::dashboard::{
    layout::page_frame::RulesSettings,
    shared::{
        discord::discord_text::{Piece, pieces},
        forms::form_choices::{Choice, channel_name, with_missing_choices},
        writing::translated_texts::{text, text_with, without_custom_emoji},
    },
};

/// `/state`, of which this page reads the rules.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    regulation_message_id: Option<String>,
    regulation_rules: Vec<Article>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Article {
    id: String,
    title: String,
    description: String,
    emoji: Option<String>,
    sort_order: i64,
    enabled: bool,
}

#[derive(Serialize)]
pub struct Rules {
    is_published: bool,
    status: String,
    channel_id: String,
    channels: Vec<Choice>,
    /// Why they can't be published yet.
    unready: Option<String>,
    count: String,
    articles: Vec<ShownArticle>,
}

#[derive(Serialize)]
struct ShownArticle {
    id: String,
    emoji: Vec<Piece>,
    title: Vec<Piece>,
    description: Vec<Piece>,
    is_on: bool,
    edit_label: String,
    delete_question: String,
    draft: Draft,
}

/// What the dialog is filled with.
#[derive(Serialize)]
struct Draft {
    id: String,
    title: String,
    description: String,
    emoji: String,
    enabled: bool,
}

impl Rules {
    pub fn of(published: Published, saved: &RulesSettings, channels: Vec<Choice>) -> Self {
        let mut articles = published.regulation_rules;
        articles.sort_by(|one, other| {
            (one.sort_order, &one.title).cmp(&(other.sort_order, &other.title))
        });
        let own = &saved.regulation_channel_id;
        let channel_id = if own.is_empty() {
            &saved.config_channel_id
        } else {
            own
        };
        let mut channel = if channel_id.is_empty() {
            text("regulation_no_channel")
        } else {
            channel_name(channel_id, &channels)
        };
        if own.is_empty() && !channel_id.is_empty() {
            channel = format!("{channel} {}", text("regulation_default_config_suffix"));
        }
        let is_published = published
            .regulation_message_id
            .is_some_and(|id| !id.is_empty());
        let unready = if articles.is_empty() {
            Some("regulation_no_articles_title")
        } else if channel_id.is_empty() {
            Some("regulation_no_publish_channel")
        } else {
            None
        };
        let active = articles.iter().filter(|article| article.enabled).count();
        let saved_channel = Some(own.clone()).filter(|id| !id.is_empty());
        Self {
            is_published,
            status: if is_published {
                text_with("regulation_pub_published", &[("channel", &channel)])
            } else {
                text("regulation_pub_unpublished")
            },
            channels: with_missing_choices(channels, &[&saved_channel], "#"),
            channel_id: own.clone(),
            unready: unready.map(text),
            count: text_with(
                "regulation_stats_active",
                &[
                    ("active", &active.to_string()),
                    ("total", &articles.len().to_string()),
                ],
            ),
            articles: articles
                .into_iter()
                .enumerate()
                .map(|(index, article)| ShownArticle::of(index + 1, article))
                .collect(),
        }
    }
}

impl ShownArticle {
    fn of(number: usize, article: Article) -> Self {
        let emoji = article.emoji.unwrap_or_default();
        let named = format!("{} {}", without_custom_emoji(&emoji), article.title);
        Self {
            emoji: pieces(&emoji),
            title: pieces(&article.title),
            description: pieces(&article.description),
            is_on: article.enabled,
            edit_label: text_with(
                "regulation_article_open_edit",
                &[("n", &number.to_string())],
            ),
            delete_question: text_with("regulation_delete_modal_desc", &[("rule", named.trim())]),
            id: article.id.clone(),
            draft: Draft {
                id: article.id,
                title: article.title,
                description: article.description,
                emoji,
                enabled: article.enabled,
            },
        }
    }
}
