//! The article being written: a new one, or one of the server's.
use runique::prelude::*;

use super::saved::Article;
use crate::pages::dashboard::shared::translated_texts::text;

/// As `components/news/editor.html` takes it.
#[derive(Serialize)]
pub struct Editor {
    heading: String,
    save: String,
    writes: String,
    says: String,
    title: String,
    content: String,
    summary: String,
    image: String,
    category: String,
    subcategory: String,
    published: bool,
}

impl Editor {
    /// `api`: where the articles are written.
    pub fn of(article: Option<&Article>, api: &str) -> Self {
        let or_empty = |text: &Option<String>| text.clone().unwrap_or_default();
        match article {
            Some(article) => Self {
                heading: text("news_edit_title"),
                save: text("news_update_btn"),
                writes: format!("PATCH {api}/{}", article.id),
                says: text("news_toast_updated"),
                title: article.title.clone(),
                content: article.content.clone(),
                summary: or_empty(&article.summary),
                image: or_empty(&article.image_url),
                category: article.category.clone(),
                subcategory: or_empty(&article.subcategory),
                published: article.published,
            },
            None => Self {
                heading: text("news_create_title"),
                save: text("news_submit_create_btn"),
                writes: format!("POST {api}"),
                says: text("news_toast_created"),
                title: String::new(),
                content: String::new(),
                summary: String::new(),
                image: String::new(),
                category: text("news_cat_update"),
                subcategory: String::new(),
                published: false,
            },
        }
    }
}
