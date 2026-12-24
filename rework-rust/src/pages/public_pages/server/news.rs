//! `/{guild_id}/news`: the articles a server published, by category then by
//! subcategory, the latest first. The script filters them.
use std::cmp::Reverse;

use runique::{axum::extract::Request, prelude::serde_json::json, prelude::*};

use super::{GuildInPath, moment, open_public_page, rendered};
use base::{common::web::request, settings::SETTINGS};
use guild_news::read_public;
use pages_core::dashboard::shared::{
    answers::{
        refusal_texts,
        route_answers::{path_of, read_answer_or_why},
    },
    figures::measures::PageTab,
    writing::{
        local_dates::LocalDate,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/public_server/news.html";
const OLD_AS: &str = "news";
/// The usual categories, offered as a filter.
const CATEGORIES: [&str; 5] = [
    "news_cat_update",
    "news_cat_patch",
    "news_cat_announcement",
    "news_cat_blog",
    "news_cat_staff",
];

const TEXTS: &[&str] = &[
    "common_retry",
    "news_badge_published",
    "news_empty_desc",
    "news_empty_title",
    "news_filter_all",
    "news_filter_label",
    "news_forum_articles_count",
    "news_forum_categories_count",
    "news_forum_subjects_count",
    "news_forum_view_badge",
    "news_forum_view_desc",
    "news_forum_view_title",
    "news_page_desc_public",
    "news_page_title",
    "news_rss_card_desc",
    "news_rss_card_title",
    "news_rss_copied_toast",
    "news_rss_copy_tooltip",
    "news_search_ph",
];

/// What `guild::news::read_public` answers of an article.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Article {
    title: String,
    summary: Option<String>,
    image_url: Option<String>,
    category: String,
    subcategory: Option<String>,
    published_at: DateTime<Utc>,
    author_name: String,
    author_avatar: Option<String>,
}

/// What `pages/public_server/news.html` shows.
#[derive(Serialize)]
struct NewsPage {
    feed: String,
    failure: Option<String>,
    /// The only one a visitor has.
    tabs: Vec<PageTab>,
    categories: Vec<String>,
    sections: Vec<Category>,
    text: Texts,
}

#[derive(Serialize)]
struct Category {
    name: String,
    #[serde(skip)]
    count: usize,
    subcategories: Vec<Subcategory>,
}

#[derive(Serialize)]
struct Subcategory {
    name: String,
    articles: Vec<Shown>,
}

#[derive(Serialize)]
struct Shown {
    title: String,
    summary: Option<String>,
    image: Option<String>,
    category: String,
    subcategory: Option<String>,
    author: String,
    author_avatar: Option<String>,
    date: LocalDate,
    /// What the search reads: the title, the summary, the author.
    words: String,
}

fn filled(value: &Option<String>) -> Option<String> {
    value.clone().filter(|value| !value.trim().is_empty())
}

impl Article {
    fn shown(&self) -> Shown {
        let summary = filled(&self.summary);
        Shown {
            words: [
                self.title.as_str(),
                summary.as_deref().unwrap_or_default(),
                self.author_name.as_str(),
            ]
            .join("\n"),
            title: self.title.clone(),
            summary,
            image: filled(&self.image_url),
            category: self.category.clone(),
            subcategory: filled(&self.subcategory),
            author: self.author_name.clone(),
            author_avatar: filled(&self.author_avatar),
            date: moment(&self.published_at),
        }
    }
}

/// What articles have in common, with them.
type Group = (String, Vec<Article>);

/// `articles` kept by what `name_of` says of each, in the order they come.
fn by_name(articles: Vec<Article>, name_of: impl Fn(&Article) -> String) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for article in articles {
        let name = name_of(&article);
        match groups.iter_mut().find(|(known, _)| *known == name) {
            Some((_, kept)) => kept.push(article),
            None => groups.push((name, vec![article])),
        }
    }
    groups
}

fn sections(articles: Vec<Article>) -> Vec<Category> {
    let named = |name: &str, usual: &str| match name.trim() {
        "" => text(usual),
        name => name.to_string(),
    };
    let mut sections: Vec<_> = by_name(articles, |article| {
        named(&article.category, "news_uncategorized")
    })
    .into_iter()
    .map(|(name, articles)| {
        let count = articles.len();
        let subcategories = by_name(articles, |article| {
            let subcategory = article.subcategory.as_deref().unwrap_or_default();
            named(subcategory, "news_general")
        });
        Category {
            name,
            count,
            subcategories: subcategories
                .into_iter()
                .map(|(name, articles)| Subcategory {
                    name,
                    articles: articles.iter().map(Article::shown).collect(),
                })
                .collect(),
        }
    })
    .collect();
    sections.sort_by_cached_key(|section| (Reverse(section.count), section.name.to_lowercase()));
    sections
}

pub async fn news(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match open_public_page(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let answer = read_answer_or_why::<Vec<Article>>(async {
        let path: Path<request::GuildInPath> = path_of(json!({ "guild_id": guild_id }))?;
        read_public(Extension(engine), path).await
    })
    .await;
    let (articles, failure) = match answer {
        Ok(articles) => (articles, None),
        Err(refusal) => (Vec::new(), Some(refusal_texts::refusal_text(refusal))),
    };
    let page = NewsPage {
        feed: format!("{}/api/public/rss/{guild_id}", SETTINGS.dashboard_url),
        failure,
        tabs: vec![PageTab {
            label: text("news_tab_articles"),
            icon: "rss",
            href: format!("/{guild_id}/news"),
            active: true,
        }],
        categories: CATEGORIES.iter().map(|name| text(name)).collect(),
        sections: sections(articles),
        text: texts(TEXTS),
    };
    rendered(request, TEMPLATE, "news", &page).await
}
