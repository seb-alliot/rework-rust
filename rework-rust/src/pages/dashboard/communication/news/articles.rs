//! The articles of the server, as a table the page's script filters.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::saved::{Article, filled};
use tools::{
    page::page_links::query_of,
    writing::translated_texts::{date_and_time, text},
};

/// As `components/news/articles.html` takes them.
#[derive(Serialize)]
pub struct Articles {
    rows: Vec<Row>,
    may_edit: bool,
    delete_question: String,
}

#[derive(Serialize)]
struct Row {
    title: String,
    summary: Option<String>,
    image: Option<String>,
    category: String,
    subcategory: Option<String>,
    author: String,
    author_avatar: Option<String>,
    date: String,
    published: bool,
    /// What the search reads, in small letters: the title, the summary, the author.
    words: String,
    id: String,
    edit: String,
}

impl Articles {
    /// `here`: the list.
    pub fn of(articles: Vec<Article>, may_edit: bool, here: &str, zone: &Tz) -> Self {
        let row = |article: Article| {
            let summary = filled(article.summary);
            let words = [
                article.title.as_str(),
                summary.as_deref().unwrap_or_default(),
                article.author_name.as_str(),
            ]
            .join("\n")
            .to_lowercase();
            let date = article.published_at.parse::<DateTime<Utc>>();
            Row {
                title: article.title,
                image: filled(article.image_url),
                category: article.category,
                subcategory: filled(article.subcategory),
                author: article.author_name,
                author_avatar: filled(article.author_avatar),
                date: date.map_or_else(|_| article.published_at, |date| date_and_time(&date, zone)),
                published: article.published,
                words,
                summary,
                edit: format!("{here}{}", query_of(&[("edit", &article.id)])),
                id: article.id,
            }
        };
        Self {
            rows: articles.into_iter().map(row).collect(),
            may_edit,
            delete_question: text("news_confirm_delete_article"),
        }
    }
}
