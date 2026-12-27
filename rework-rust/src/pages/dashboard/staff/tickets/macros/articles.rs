//! The knowledge base of the support: what the staff posts with `/kb`, and the bot offers
//! before a ticket opens. Laid out as the prepared answers.
use runique::prelude::{
    serde_json::{Value, json, to_value},
    *,
};

use crate::PATH;
use dashboard_frame::visit::member_visit::Visit;
use guild_tickets::{self as tickets, formulaires::ArticleDetails};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

/// The keywords shown on a card.
const SHOWN_KEYWORDS: usize = 4;

/// `/tickets/articles`.
#[derive(Deserialize)]
struct Answer {
    articles: Vec<Article>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Article {
    #[serde(skip_serializing)]
    id: String,
    title: String,
    category: Option<String>,
    content: String,
    keywords: Vec<String>,
    ticket_type_ids: Vec<String>,
    enabled: bool,
    position: i64,
    #[serde(skip_serializing)]
    suggested_count: i64,
    #[serde(skip_serializing)]
    resolved_count: i64,
    #[serde(skip_serializing)]
    posted_count: i64,
}

impl Article {
    /// What it spared the staff.
    fn score(&self) -> i64 {
        self.resolved_count + self.posted_count
    }
}

/// As `components/tickets/articles.html` takes it.
#[derive(Serialize)]
pub(super) struct Articles {
    cards: Vec<Card>,
    categories: Vec<String>,
    new: String,
    editor: Option<Editor>,
}

#[derive(Serialize)]
struct Card {
    id: String,
    title: String,
    category: Option<String>,
    content: String,
    /// What the search looks in.
    words: String,
    chips: Vec<String>,
    uses: String,
    /// Against the most useful one, out of 100.
    bar: f64,
    enabled: bool,
    switch_label: String,
    edit: String,
    /// For who deletes.
    deletion: Option<String>,
}

#[derive(Serialize)]
struct Editor {
    title: String,
    /// Which one is changed, `new` for one more.
    id: String,
    closes_to: String,
    article: Option<Article>,
    keywords: String,
    picked_types: Vec<String>,
    types: Vec<Choice>,
    enabled: bool,
    longest: usize,
    too_long: String,
}

async fn all(visit: &Visit) -> Option<Vec<Article>> {
    let read = tickets::setup::articles::read(visit.engine(), visit.member.clone());
    Some(read_answer::<Answer>(read).await?.articles)
}

/// The article `id` as its route adds one, under a name that says it is a copy.
pub async fn copied(visit: &Visit, id: &str) -> Option<Value> {
    let mut article = all(visit).await?.into_iter().find(|each| each.id == id)?;
    let name = text_with("tkm2_copy_name", &[("name", &article.title)]);
    // The route cuts it to its length.
    article.title = name;
    to_value(article).ok()
}

/// What its route reads to turn an article on or off.
pub fn switched(is_on: bool) -> Value {
    json!({ "enabled": is_on })
}

/// `None` when the bot doesn't answer.
pub(super) async fn load(
    visit: &Visit,
    edited: Option<&str>,
    types: Vec<Choice>,
    deletes: bool,
) -> Option<Articles> {
    let articles = all(visit).await?;
    let tab = link_to(visit.guild_id(), &format!("{PATH}/macros?section=articles"));
    let named = articles.iter().filter_map(|each| each.category.clone());
    let mut categories: Vec<String> = named.collect();
    categories.sort();
    categories.dedup();
    let most = articles.iter().map(Article::score).max();
    let most = most.unwrap_or_default().max(1) as f64;
    let editor = edited.and_then(|edited| {
        let opened = articles.iter().find(|each| each.id == edited);
        (edited == "new" || opened.is_some()).then(|| Editor::of(opened, &tab, types))
    });
    let cards = articles.iter();
    Some(Articles {
        cards: cards
            .map(|each| Card::of(each, &tab, most, deletes))
            .collect(),
        categories,
        new: format!("{tab}&article=new"),
        editor,
    })
}

impl Card {
    fn of(each: &Article, tab: &str, most: f64, deletes: bool) -> Self {
        let category = each.category.clone().unwrap_or_default();
        let words = [&each.title, &category, &each.content];
        let words = words.into_iter().chain(&each.keywords).map(String::as_str);
        let name = [("name", each.title.as_str())];
        Self {
            id: each.id.clone(),
            title: each.title.clone(),
            category: each.category.clone(),
            content: each.content.clone(),
            words: words.collect::<Vec<_>>().join("\n").to_lowercase(),
            chips: each.keywords.iter().take(SHOWN_KEYWORDS).cloned().collect(),
            uses: text_with(
                "kbl_stats",
                &[
                    ("suggested", &number(each.suggested_count)),
                    ("solved", &number(each.resolved_count)),
                    ("posted", &number(each.posted_count)),
                ],
            ),
            bar: (each.score() as f64 / most * 100.0).round(),
            enabled: each.enabled,
            switch_label: text_with("tkm2_toggle", &name),
            edit: format!("{tab}&article={}", urlencoding::encode(&each.id)),
            deletion: deletes.then(|| text_with("kbl_delete_desc", &name)),
        }
    }
}

impl Editor {
    fn of(opened: Option<&Article>, tab: &str, types: Vec<Choice>) -> Self {
        let longest = ArticleDetails::LONGEST_CONTENT;
        let title = opened.map_or("kbl_new", |_| "kbl_edit_title");
        Self {
            title: text(title),
            id: opened.map_or_else(|| "new".to_string(), |each| each.id.clone()),
            closes_to: tab.to_string(),
            keywords: opened
                .map(|each| each.keywords.join(", "))
                .unwrap_or_default(),
            picked_types: opened
                .map(|each| each.ticket_type_ids.clone())
                .unwrap_or_default(),
            article: opened.cloned(),
            types,
            enabled: opened.is_none_or(|each| each.enabled),
            longest,
            too_long: text_with("kbl_err_too_long", &[("max", &longest.to_string())]),
        }
    }
}
