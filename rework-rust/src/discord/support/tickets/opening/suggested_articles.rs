//! Before a ticket opens, the articles that may answer what its member just wrote.
// Bot: ticketKbService.ts.
use runique::prelude::*;

use super::create;
use base_database::server_part::ServerPart;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use base_security::crypto::random_text;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, ComponentCall},
};
use entities_support::ticket_kb_article::Model;
use guild_tickets::{
    cycle::opening::Wanted,
    records::journal::PRIMARY,
    setup::{
        settings::TicketSettings,
        suggested_articles::{Shown, count, suggested},
    },
};

const LONGEST_TITLE: usize = 256;
const LONGEST_TEXT: usize = 4000;
/// How long the member has to read them.
const KEPT_SECONDS: u64 = 600;

const SOLVED: &str = "ticket:kbres:";
const STILL_WANTED: &str = "ticket:kbopen:";

/// The ticket that waits for the member: the name of a button can't hold what they wrote.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    type_id: String,
    reason: String,
    description: String,
    article_ids: Vec<String>,
}

/// With the member in it: the button of another finds nothing.
fn key_of(guild_id: &str, user_id: &str, token: &str) -> String {
    format!("ticket-kb:{guild_id}:{user_id}:{token}")
}

/// Shows the articles that may answer; `false` when there is none, and the ticket opens.
// Bot: `buildOpeningSuggestion`.
pub async fn suggest(
    call: &Call,
    guild_id: &str,
    type_id: &str,
    wanted: &Wanted<'_>,
) -> Result<bool, Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let text = format!("{}\n{}", wanted.subject, wanted.description);
    let articles = suggested(db, guild_id, &text, type_id).await?;
    if articles.is_empty() {
        return Ok(false);
    }
    let Some(token) = random_text::<6>() else {
        return Ok(false);
    };
    let waiting = Waiting {
        type_id: type_id.to_string(),
        reason: wanted.subject.to_string(),
        description: wanted.description.to_string(),
        article_ids: articles.iter().map(|article| article.id.clone()).collect(),
    };
    let key = key_of(guild_id, &call.user_id, &token);
    keep(&call.engine, &key, &waiting, KEPT_SECONDS).await;
    count(db, &waiting.article_ids, Shown::Suggested).await?;

    let foot = said(lang, "tkb_footer");
    let button = |style: Style, name: &str, label: &str| {
        Button::new(style, format!("{name}{token}"), said(lang, label))
    };
    let buttons = vec![
        button(Style::Success, SOLVED, "tkb_btn_solved"),
        button(Style::Secondary, STILL_WANTED, "tkb_btn_open"),
    ];
    let shown = articles.iter().map(|article| drawn(article, &foot));
    let message = Message {
        content: Some(said(lang, "tkb_suggest_intro")),
        embeds: shown.collect(),
        components: Some(vec![Component::buttons(buttons)]),
        ..Message::default()
    };
    call.edit_answer(&message).await?;
    Ok(true)
}

// Bot: `kbArticleEmbed`.
fn drawn(article: &Model, foot: &str) -> Embed {
    let category = article.category.as_deref();
    Embed {
        title: cut_text(&article.title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(&article.content, LONGEST_TEXT).to_string()),
        color: PRIMARY,
        footer: Some(match category.filter(|category| !category.is_empty()) {
            Some(category) => format!("{foot} · {category}"),
            None => foot.to_string(),
        }),
        ..Embed::default()
    }
}

/// `ticket:kbres:{token}`: the articles answered, no ticket opens.
pub async fn solved(call: &ComponentCall) -> Result<(), Failed> {
    let Some((_, waiting)) = taken(call, SOLVED).await? else {
        return Ok(());
    };
    count(&call.engine.db, &waiting.article_ids, Shown::Solved).await?;
    write_over(call, "tkb_solved_thanks").await
}

/// `ticket:kbopen:{token}`: the ticket opens all the same.
pub async fn still_wanted(call: &ComponentCall) -> Result<(), Failed> {
    let Some((guild_id, waiting)) = taken(call, STILL_WANTED).await? else {
        return Ok(());
    };
    write_over(call, "tkb_opening").await?;
    let Some(settings) = TicketSettings::of_server(&call.engine.db, guild_id).await? else {
        return write_over(call, "y3_ticket_no_config").await;
    };
    let wanted = Wanted {
        type_id: Some(&waiting.type_id),
        subject: &waiting.reason,
        description: &waiting.description,
    };
    create(call, guild_id, &settings, wanted).await
}

/// What waited for the member, and the server it is for: it waits no more. Tells them when
/// nothing did.
async fn taken<'a>(
    call: &'a ComponentCall,
    name: &str,
) -> Result<Option<(&'a str, Waiting)>, Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(None);
    };
    let token = call.custom_id.strip_prefix(name).unwrap_or_default();
    let key = key_of(guild_id, &call.user_id, token);
    let Some(waiting) = kept_as::<Waiting>(&call.engine, &key).await else {
        write_over(call, "tkb_expired").await?;
        return Ok(None);
    };
    forget_key(&call.engine, &key).await;
    Ok(Some((guild_id, waiting)))
}

/// Puts the text `name` in place of the articles and their buttons.
async fn write_over(call: &ComponentCall, name: &str) -> Result<(), Failed> {
    let told = Message::text(said(call.lang, name)).with_components(Vec::new());
    call.update(told).await
}
