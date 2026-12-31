//! The wiki of a site as the bot quotes it: the pages anybody may read, and the search in
//! what they say.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::Order,
};
use sea_query::{
    ExprTrait, Func,
    extension::postgres::{PgBinOper, PgFunc},
};

use crate::document::normalized;
use base_writing::{format::without_accents, sent_values::cut_text};
use entities_websites::{
    community_site as site,
    site_page::{Column, Entity, SitePageKind, SiteVisibility},
};
use guild_core::features;

/// The module of the sites, in the registry.
const SITE: &str = "site";
const MOST_WORDS: usize = 8;
/// How much of a page is looked through for its extract.
const LONGEST_READ: usize = 20_000;
/// What an extract shows on each side of the first word found.
const AROUND: usize = 110;

/// The site of the server that visitors may open: published, not suspended, its module on.
pub async fn open_site(db: &ADb, guild_id: &str) -> Result<Option<site::Model>, DbErr> {
    let found = search!(
        site::Entity => GuildId eq guild_id, Published eq true, SuspendedAt isnull
    )
    .first(db)
    .await?;
    let Some(found) = found else {
        return Ok(None);
    };
    let server = features::of_server_named(db, guild_id).await?;
    let is_running = server.is_some_and(|(.., running)| running.get(SITE) == Some(&true));
    Ok(is_running.then_some(found))
}

/// A page by its name.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub struct Titled {
    pub id: Pk,
    slug: String,
    published_title: Option<String>,
}

impl Titled {
    pub fn title(&self) -> &str {
        self.published_title.as_deref().unwrap_or(&self.slug)
    }
}

/// The pages of the wiki anybody may read, in their order.
pub async fn public_pages(db: &ADb, site_id: &str) -> Result<Vec<Titled>, DbErr> {
    const MOST: u64 = 2000;

    public(site_id)
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::PublishedTitle)
        .limit(MOST)
        .into_partial_model()
        .all(db)
        .await
}

fn public(site_id: &str) -> Select<Entity> {
    search!(Entity =>
        SiteId eq site_id, Kind eq SitePageKind::Wiki, Visibility eq SiteVisibility::Public,
        PublishedAt not_null, ArchivedAt isnull)
    .into_select()
}

/// A page as it is quoted.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub struct Quoted {
    pub slug: String,
    published_title: Option<String>,
    excerpt: Option<String>,
    published_content: Option<Value>,
    pub published_at: Option<runique::chrono::NaiveDateTime>,
}

impl Quoted {
    pub fn title(&self) -> &str {
        self.published_title.as_deref().unwrap_or(&self.slug)
    }

    /// Its summary, else what it begins with.
    pub fn summary(&self) -> String {
        const LONGEST: usize = 1200;

        match self
            .excerpt
            .as_deref()
            .filter(|excerpt| !excerpt.is_empty())
        {
            Some(excerpt) => excerpt.to_string(),
            None => self.text(LONGEST),
        }
    }

    fn text(&self, longest: usize) -> String {
        let content = self.published_content.as_ref();
        content.map_or_else(String::new, |content| {
            text_of(&normalized(content), longest)
        })
    }
}

pub async fn public_page(db: &ADb, site_id: &str, id: &str) -> Result<Option<Quoted>, DbErr> {
    public(site_id)
        .filter(Column::Id.eq(id))
        .into_partial_model()
        .one(db)
        .await
}

/// A page found, and where: the words looked for in bold.
pub struct Found {
    pub page: Quoted,
    pub extract: String,
}

/// The `most` pages that hold every word of `typed`, or a word beginning with it, the
/// closest first.
// Bot: siteSearch.ts, `searchSite`.
pub async fn search(db: &ADb, site_id: &str, typed: &str, most: u64) -> Result<Vec<Found>, DbErr> {
    let words = words_of(typed);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let beginnings: Vec<String> = words.iter().map(|word| format!("{word}:*")).collect();
    // Neither accents nor grammar: `searchText` is kept without them.
    let simple = || Expr::val("simple").cast_as("regconfig");
    let text = Func::cust("to_tsvector")
        .arg(simple())
        .arg(Expr::col(Column::SearchText));
    let looked_for = Func::cust("to_tsquery")
        .arg(simple())
        .arg(beginnings.join(" & "));
    let holds = Expr::from(text.clone()).binary(PgBinOper::Matches, looked_for.clone());
    let closeness = PgFunc::ts_rank(Expr::from(text), Expr::from(looked_for));
    let pages: Vec<Quoted> = public(site_id)
        .filter(holds)
        .order_by(Expr::from(closeness), Order::Desc)
        .limit(most)
        .into_partial_model()
        .all(db)
        .await?;
    let found = pages.into_iter().map(|page| Found {
        extract: extract(&page.text(LONGEST_READ), &words),
        page,
    });
    Ok(found.collect())
}

/// The words typed, once each, in letters and digits only.
fn words_of(typed: &str) -> Vec<String> {
    let typed = without_accents(typed);
    let mut words: Vec<String> = Vec::new();
    let parts = typed.split(|letter: char| !letter.is_ascii_alphanumeric());
    for word in parts.filter(|word| word.len() >= 2) {
        if words.len() < MOST_WORDS && !words.iter().any(|known| known == word) {
            words.push(word.to_string());
        }
    }
    words
}

/// What a document says, on one line, in `longest` letters at most.
fn text_of(document: &Value, longest: usize) -> String {
    let mut said = String::new();
    for block in document["content"].as_array().into_iter().flatten() {
        add_text(&mut said, block, longest);
    }
    let words: Vec<&str> = said.split_whitespace().collect();
    cut_text(&words.join(" "), longest).to_string()
}

fn add_text(said: &mut String, node: &Value, longest: usize) {
    if said.len() >= longest * 4 {
        return;
    }
    let kind = node["type"].as_str().unwrap_or_default();
    if kind == "text" {
        said.push_str(node["text"].as_str().unwrap_or_default());
        return;
    }
    let beside = match kind {
        "faqItem" => node["attrs"]["question"].as_str(),
        "image" => node["attrs"]["caption"].as_str(),
        _ => None,
    };
    if let Some(beside) = beside {
        said.extend([" ", beside, " "]);
    }
    for part in node["content"].as_array().into_iter().flatten() {
        add_text(said, part, longest);
    }
    said.push(' ');
}

/// A letter without its accent, as the words are looked for.
fn plain(letter: char) -> char {
    let folded = without_accents(letter.encode_utf8(&mut [0; 4]));
    folded.chars().next().unwrap_or(letter)
}

/// The text around the first word found, every word found in bold.
fn extract(text: &str, words: &[String]) -> String {
    let letters: Vec<char> = text.chars().collect();
    let plain: Vec<char> = letters.iter().copied().map(plain).collect();
    let words: Vec<Vec<char>> = words.iter().map(|word| word.chars().collect()).collect();
    let first = words
        .iter()
        .filter_map(|word| plain.windows(word.len()).position(|part| part == word))
        .min()
        .unwrap_or(0);
    let start = first.saturating_sub(AROUND);
    let end = letters.len().min(first + AROUND);

    let mut extract = String::new();
    if start > 0 {
        extract.push('…');
    }
    let mut at = start;
    while at < end {
        let longest = words
            .iter()
            .filter(|word| at + word.len() <= end && plain[at..].starts_with(word))
            .map(Vec::len)
            .max();
        match longest {
            Some(length) => {
                extract.push_str("**");
                extract.extend(&letters[at..at + length]);
                extract.push_str("**");
                at += length;
            }
            None => {
                extract.push(letters[at]);
                at += 1;
            }
        }
    }
    if end < letters.len() {
        extract.push('…');
    }
    extract
}
