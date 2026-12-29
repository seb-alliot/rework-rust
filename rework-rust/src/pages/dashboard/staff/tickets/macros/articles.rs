//! The knowledge base of the support: what the staff posts with `/kb`, and the bot offers
//! before a ticket opens. Laid out as the prepared answers.
use std::collections::BTreeSet;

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

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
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
pub(super) struct Articles<'a> {
    cards: Vec<Card<'a>>,
    categories: BTreeSet<&'a str>,
    new: String,
    editor: Option<Editor<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    id: &'a str,
    title: &'a str,
    category: Option<&'a str>,
    content: &'a str,
    /// What the search looks in.
    words: String,
    chips: &'a [String],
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
struct Editor<'a> {
    title: String,
    /// Which one is changed, `new` for one more.
    id: &'a str,
    closes_to: String,
    article: Option<&'a Article>,
    keywords: String,
    picked_types: &'a [String],
    types: &'a [Choice],
    enabled: bool,
    longest: usize,
    too_long: String,
}

pub(super) async fn all(visit: &Visit) -> Option<Vec<Article>> {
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

impl<'a> Articles<'a> {
    /// `edited`: the one written, `new` for one more.
    pub(super) fn of(
        articles: &'a [Article],
        guild_id: &str,
        edited: Option<&str>,
        types: &'a [Choice],
        deletes: bool,
    ) -> Self {
        let tab = link_to(guild_id, &format!("{PATH}/macros?section=articles"));
        let categories = articles.iter().filter_map(|each| each.category.as_deref());
        let most = articles.iter().map(Article::score).max();
        let most = most.unwrap_or_default().max(1) as f64;
        let editor = edited.and_then(|edited| {
            let opened = articles.iter().find(|each| each.id == edited);
            (edited == "new" || opened.is_some()).then(|| Editor::of(opened, &tab, types))
        });
        let cards = articles.iter();
        Self {
            cards: cards
                .map(|each| Card::of(each, &tab, most, deletes))
                .collect(),
            categories: categories.collect(),
            new: format!("{tab}&article=new"),
            editor,
        }
    }
}

impl<'a> Card<'a> {
    fn of(each: &'a Article, tab: &str, most: f64, deletes: bool) -> Self {
        let category = each.category.as_deref();
        let words = [&each.title, category.unwrap_or_default(), &each.content];
        let words = words
            .into_iter()
            .chain(each.keywords.iter().map(String::as_str));
        let name = [("name", each.title.as_str())];
        Self {
            id: &each.id,
            title: &each.title,
            category,
            content: &each.content,
            words: words.collect::<Vec<_>>().join("\n").to_lowercase(),
            chips: &each.keywords[..each.keywords.len().min(SHOWN_KEYWORDS)],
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
            edit: format!("{tab}&article={}", runique::urlencoding::encode(&each.id)),
            deletion: deletes.then(|| text_with("kbl_delete_desc", &name)),
        }
    }
}

impl<'a> Editor<'a> {
    fn of(opened: Option<&'a Article>, tab: &str, types: &'a [Choice]) -> Self {
        let longest = ArticleDetails::LONGEST_CONTENT;
        let title = opened.map_or("kbl_new", |_| "kbl_edit_title");
        Self {
            title: text(title),
            id: opened.map_or("new", |each| &each.id),
            closes_to: tab.to_string(),
            keywords: opened
                .map(|each| each.keywords.join(", "))
                .unwrap_or_default(),
            picked_types: opened.map_or(&[], |each| &each.ticket_type_ids),
            article: opened,
            types,
            enabled: opened.is_none_or(|each| each.enabled),
            longest,
            too_long: text_with("kbl_err_too_long", &[("max", &longest.to_string())]),
        }
    }
}
