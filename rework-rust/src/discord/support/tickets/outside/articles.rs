//! `/kb`: posts an article of the knowledge base in the channel, a ticket or not. Only for
//! who handles the tickets, down to the titles it completes with.
// Bot: kb.ts, ticketKbService.ts.
use runique::{prelude::*, sea_orm::ExprTrait};

use crate::{
    answers,
    ticket_here::{TicketHere, is_admin},
};
use base_database::{data_server::data_server_of, db::now, server_part::ServerPart};
use base_discord::requests::messages::{Embed, Message};
use base_writing::{format::without_accents, sent_values::cut_text};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, CommandCall, Suggestion},
};
use entities_support::ticket_kb_article::{Column, Entity, Model};
use guild_tickets::{
    cycle::{finding, staff_work::roles::access_roles},
    records::journal::PRIMARY,
    setup::settings::TicketSettings,
};

/// What Discord shows of a completion.
const LONGEST_NAME: usize = 100;
const LONGEST_TITLE: usize = 256;
const LONGEST_CONTENT: usize = 4000;
/// Before the identifier of an article picked among the completions.
const PICKED: &str = "id:";

pub async fn post(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return answers::tell_text(call, "c7_kb_err_guild_only").await;
    };
    let db = &call.engine.db;
    let Some(home) = home_of_staff(call, guild_id).await? else {
        return answers::tell_text(call, "c7_ticket_access_err_staff_only").await;
    };
    let asked = call.text("article").unwrap_or_default().trim();
    let Some(article) = find(db, &home, asked).await? else {
        return answers::tell_text(call, "c7_kb_err_not_found").await;
    };

    let foot = said(call.lang, "tkb_footer");
    let embed = Embed {
        title: cut_text(&article.title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(&article.content, LONGEST_CONTENT).to_string()),
        color: PRIMARY,
        footer: Some(match category_of(&article) {
            Some(category) => format!("{foot} · {category}"),
            None => foot,
        }),
        ..Embed::default()
    };
    call.answer(&Message::embed(embed)).await?;
    count_one_more(db, Column::PostedCount, &[article.id]).await;
    Ok(())
}

pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let home = match call.guild_id.as_deref() {
        Some(guild_id) => home_of_staff(call, guild_id).await?,
        None => None,
    };
    let Some(home) = home else {
        return call.suggest(&[]).await;
    };
    let typed = call.typed().map_or("", |(_, typed)| typed);
    let found = matching(&call.engine.db, &home, typed).await?;
    let suggestions: Vec<Suggestion> = found
        .iter()
        .map(|article| {
            let name = match category_of(article) {
                Some(category) => format!("{category} · {}", article.title),
                None => article.title.clone(),
            };
            Suggestion {
                name: cut_text(&name, LONGEST_NAME).to_string(),
                value: format!("{PICKED}{}", article.id),
            }
        })
        .collect();
    call.suggest(&suggestions).await
}

/// The server whose articles who asks may post, `None` when they don't handle the tickets
/// here: the one of the ticket on the server of the staff, which has neither articles nor
/// roles of its own.
async fn home_of_staff(call: &Call, guild_id: &str) -> Result<Option<String>, DbErr> {
    let db = &call.engine.db;
    let channel_id = call.channel_ids.first().map_or("", String::as_str);
    let ticket = finding::in_channel(db, guild_id, channel_id).await?;
    let relayed = ticket.filter(|ticket| ticket.staff_server_guild_id.as_deref() == Some(guild_id));
    if let Some(ticket) = relayed {
        let here = TicketHere::seen_from(db, guild_id, ticket).await?;
        let here = here.filter(|here| here.is_staff(call));
        return Ok(here.map(|here| finding::home_of(&here.ticket).to_string()));
    }
    let Some(settings) = TicketSettings::of_server(db, guild_id).await? else {
        return Ok(None);
    };
    let roles = access_roles(&settings, None, None);
    let is_staff = is_admin(call) || roles.iter().any(|role| call.role_ids.contains(role));
    Ok(is_staff.then(|| guild_id.to_string()))
}

/// The article picked, else the one with this title, else the first that holds the text.
async fn find(db: &ADb, home: &str, asked: &str) -> Result<Option<Model>, DbErr> {
    if let Some(id) = asked.strip_prefix(PICKED) {
        let data_id = data_server_of(db, home, Entity).await;
        return search!(Entity => Id eq id, GuildId eq data_id, Enabled eq true)
            .first(db)
            .await;
    }
    let mut found = matching(db, home, asked).await?;
    let title = plain(asked);
    let named = found
        .iter()
        .position(|article| plain(&article.title) == title);
    let place = named.unwrap_or(0);
    Ok((place < found.len()).then(|| found.swap_remove(place)))
}

/// The articles whose title, category or one of the keywords holds `text`, those posted the
/// most first.
async fn matching(db: &ADb, home: &str, text: &str) -> Result<Vec<Model>, DbErr> {
    let data_id = data_server_of(db, home, Entity).await;
    let mut articles = search!(
        Entity =>
        GuildId eq data_id,
        Enabled eq true,
        desc PostedCount,
        asc Position,
        asc Title
    )
    .all(db)
    .await?;
    let text = plain(text);
    articles.retain(|article| {
        let mut words = [&article.title]
            .into_iter()
            .chain(&article.category)
            .chain(&article.keywords);
        text.is_empty() || words.any(|word| plain(word).contains(&text))
    });
    Ok(articles)
}

fn plain(text: &str) -> String {
    without_accents(text).trim().to_string()
}

fn category_of(article: &Model) -> Option<&str> {
    let category = article.category.as_deref();
    category.filter(|category| !category.is_empty())
}

/// Counts these articles once more in `counted`; a failure is only logged.
pub(super) async fn count_one_more(db: &ADb, counted: Column, ids: &[String]) {
    let written = Entity::update_many()
        .col_expr(counted, Expr::col(counted).add(1))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.is_in(ids))
        .exec(db)
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "articles de tickets non comptés");
    }
}
