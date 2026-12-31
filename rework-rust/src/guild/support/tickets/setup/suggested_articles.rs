//! The articles of the knowledge base that may answer what a member writes, offered to them
//! before their ticket opens.
// Bot: ticketKbService.ts.
use std::cmp::Reverse;

use runique::prelude::*;
use sea_query::ExprTrait;

use base_database::{data_server::data_server_of, db::now};
use base_writing::{format::without_accents, sent_values::length};
use entities_support::ticket_kb_article::{Column, Entity, Model};

const MOST_SUGGESTED: usize = 3;
/// A keyword is enough alone; it takes as many words of the title.
const POINTS_OF_KEYWORD: usize = 3;
const LEAST_POINTS: usize = 3;
/// The shorter words of a title say nothing of it.
const SHORTEST_WORD: usize = 4;

/// The articles that answer `text`, the closest first, three at the most, among those kept for
/// tickets of the type `type_id`.
// Bot: `matchKbArticles`.
pub fn matching(articles: Vec<Model>, text: &str, type_id: Option<&str>) -> Vec<Model> {
    let text = without_accents(text);
    let written: HashSet<&str> = words(&text).collect();
    let is_for_type = |article: &Model| {
        let types = &article.ticket_type_ids;
        types.is_empty() || type_id.is_some_and(|id| types.iter().any(|kept| kept == id))
    };
    let points = |article: &Model| {
        let keywords = article.keywords.iter().filter(|keyword| {
            let keyword = without_accents(keyword);
            let keyword = keyword.trim();
            !keyword.is_empty() && text.contains(keyword)
        });
        let title = without_accents(&article.title);
        let in_title =
            words(&title).filter(|word| length(word) >= SHORTEST_WORD && written.contains(word));
        keywords.count() * POINTS_OF_KEYWORD + in_title.count()
    };
    let mut found: Vec<(usize, Model)> = articles
        .into_iter()
        .filter(|article| article.enabled && is_for_type(article))
        .map(|article| (points(&article), article))
        .filter(|(points, _)| *points >= LEAST_POINTS)
        .collect();
    found.sort_by_key(|(points, article)| (Reverse(*points), article.position));
    found.truncate(MOST_SUGGESTED);
    found.into_iter().map(|(_, article)| article).collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    words.filter(|word| !word.is_empty())
}

/// [`matching`] among the articles of the server `guild_id`.
pub async fn suggested(
    db: &ADb,
    guild_id: &str,
    text: &str,
    type_id: &str,
) -> Result<Vec<Model>, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let articles = search!(Entity => GuildId eq data_id, Enabled eq true)
        .all(db)
        .await?;
    Ok(matching(articles, text, Some(type_id)))
}

/// What became of articles shown to a member.
#[derive(Clone, Copy)]
pub enum Shown {
    /// Suggested before the ticket.
    Suggested,
    /// They answered: no ticket was needed.
    Solved,
}

/// Counts it on each of the articles `ids`.
pub async fn count(db: &ADb, ids: &[String], shown: Shown) -> Result<(), DbErr> {
    let counted = match shown {
        Shown::Suggested => Column::SuggestedCount,
        Shown::Solved => Column::ResolvedCount,
    };
    Entity::update_many()
        .col_expr(counted, Expr::col(counted).add(1))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.is_in(ids.iter().map(String::as_str)))
        .exec(db)
        .await?;
    Ok(())
}
