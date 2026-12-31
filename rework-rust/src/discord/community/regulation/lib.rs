//! `/rule`: an article of the rules of the server, quoted where it is asked for. The numbers
//! are those of the rules as published: the articles that are on, in their order
//! (`apps/bot/src/commands/community/regle.ts`).
use runique::prelude::*;

use base_discord::requests::messages::{Embed, Message};
use base_writing::{
    format::without_accents,
    sent_values::{FilledText, cut_text},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::{Command, Module},
    screens::panels::PRIMARY,
    sending::calls::{CommandCall, Suggestion},
};
use entities_servers::guild::{Column, Entity};
use guild_moderation::regulation::{ListedArticle, articles};

/// As in the registry of the modules.
const REGULATION: &str = "regulation";
const ARTICLE: &str = "article";
/// Before the identifier of an article, once chosen among the suggestions.
const CHOSEN: &str = "id:";

pub static MODULE: Module = Module {
    commands: &[Command::typed("rule", |call| Box::pin(quote(call)))
        .completed_by(|call| Box::pin(complete(call)))],
    ..Module::of(Some(REGULATION))
};

async fn articles_on(db: &ADb, guild_id: &str) -> Result<Vec<ListedArticle>, DbErr> {
    let mut articles = articles(db, guild_id).await?;
    articles.retain(|article| article.enabled);
    Ok(articles)
}

async fn complete(call: &CommandCall) -> Result<(), Failed> {
    const LONGEST_NAME: usize = 100;
    const MOST: usize = 25;

    let Some(guild_id) = &call.guild_id else {
        return call.suggest(&[]).await;
    };
    let typed = folded(call.typed().map_or("", |(_, typed)| typed));
    let articles = articles_on(&call.engine.db, guild_id).await?;
    let suggestions: Vec<Suggestion> = articles
        .iter()
        .zip(1..)
        .map(|(article, number)| Suggestion {
            name: cut_text(&format!("{number} · {}", article.title), LONGEST_NAME).to_string(),
            value: format!("{CHOSEN}{}", article.id),
        })
        .filter(|suggestion| folded(&suggestion.name).contains(&typed))
        .take(MOST)
        .collect();
    call.suggest(&suggestions).await
}

/// As two texts are compared: no accents, no capitals, single spaces.
fn folded(text: &str) -> String {
    let text = without_accents(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// The place of the article `typed` points at: chosen among the suggestions, by its number,
/// then by its title or what it says.
fn place_of(articles: &[ListedArticle], typed: &str) -> Option<usize> {
    let chosen = typed.strip_prefix(CHOSEN);
    let chosen = chosen.and_then(|id| articles.iter().position(|article| article.id == id));
    let numbered = || {
        let number: usize = typed.parse().ok()?;
        (1..=articles.len()).contains(&number).then(|| number - 1)
    };
    let worded = || {
        let typed = folded(typed);
        if typed.is_empty() {
            return None;
        }
        let place = |is_it: &dyn Fn(&ListedArticle) -> bool| articles.iter().position(is_it);
        place(&|article| folded(&article.title) == typed)
            .or_else(|| place(&|article| folded(&article.title).contains(&typed)))
            .or_else(|| place(&|article| folded(&article.description).contains(&typed)))
    };
    chosen.or_else(numbered).or_else(worded)
}

async fn quote(call: &CommandCall) -> Result<(), Failed> {
    const LONGEST_QUERY: usize = 80;
    const LONGEST_TITLE: usize = 256;
    const LONGEST_TEXT: usize = 4096;

    let Some(guild_id) = &call.guild_id else {
        let why = said(call.lang, "site_cmd_wiki_guild_only");
        return call.answer_privately(&Message::text(why)).await;
    };
    let db = &call.engine.db;
    let typed = call.text(ARTICLE).unwrap_or_default().trim();
    let articles = articles_on(db, guild_id).await?;
    let place = place_of(&articles, typed);
    let Some((place, article)) = place.and_then(|place| Some((place, articles.get(place)?))) else {
        let query = [("query", cut_text(typed, LONGEST_QUERY))];
        let why = said_with(call.lang, "regulation_cmd_not_found", &query);
        return call.answer_privately(&Message::text(why)).await;
    };

    let emoji = article.emoji.as_deref().map(str::trim);
    let number = (place + 1).to_string();
    let title = said_with(
        call.lang,
        "panel_regulation_article_heading",
        &[
            ("emoji", emoji.filled().unwrap_or("📌")),
            ("index", &number),
            ("title", &article.title),
        ],
    );
    let text = match article.description.trim() {
        "" => said(call.lang, "panel_regulation_article_no_desc"),
        text => text.to_string(),
    };
    let embed = Embed {
        title: cut_text(&title, LONGEST_TITLE).to_string(),
        url: published_at(db, guild_id).await?,
        description: Some(cut_text(&text, LONGEST_TEXT).to_string()),
        color: PRIMARY,
        ..Embed::default()
    };
    call.answer(&Message::embed(embed)).await
}

/// Where the whole rules are, once published.
async fn published_at(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    #[derive(DerivePartialModel)]
    #[sea_orm(entity = "Entity")]
    struct Published {
        regulation_channel_id: Option<String>,
        config_channel_id: Option<String>,
        regulation_message_ids: Option<Vec<String>>,
        regulation_message_id: Option<String>,
    }

    let found = Entity::find()
        .filter(Column::Id.eq(guild_id))
        .into_partial_model::<Published>()
        .one(db)
        .await?;
    Ok(found.and_then(|found| {
        let channel_id = found.regulation_channel_id.or(found.config_channel_id)?;
        let first = found.regulation_message_ids.unwrap_or_default();
        let message_id = first.into_iter().next().or(found.regulation_message_id)?;
        Some(format!(
            "https://discord.com/channels/{guild_id}/{channel_id}/{message_id}"
        ))
    }))
}
