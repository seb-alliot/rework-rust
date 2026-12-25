//! `POST /tickets/{ticket_id}/rename`: another name for the ticket's channel.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use super::one_ticket::{Actor, TicketInPath, find_ticket};
use crate::{
    enter,
    records::journal::{self, Event},
};
use base::{
    bot::told::live_updates::{self, tell_pages},
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{now, read_column},
        web::{request::JsonBody, response::Failure},
    },
    discord::{
        requests::messages::{self, Embed},
        server_content::{channels, emojis::Emojis},
    },
};
use entities_servers::guild;
use guild_core::access::InGuild;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Utilisateur";

/// What Discord lets a channel's name hold.
const LONGEST_NAME: usize = 100;

/// `POST /tickets/{ticket_id}/rename`, with a `name`. For administrators.
/// Nothing changes in the database: the name is the channel's.
pub async fn rename(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    let asked = sent["name"].as_str().map_or("", str::trim);
    if asked.is_empty() {
        let why = t("api.ticket_name_required");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let known = read_column::<guild::Entity, String>(
        db,
        guild::Column::Id,
        (guild::Column::Id, &member.guild_id),
    )
    .await?;
    if known.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    // Bot: ticketService.ts, `renameTicketChannel`.
    let lang = journal::spoken(&engine, &ticket.guild_id).await;
    let channel = match &ticket.channel_id {
        Some(channel_id) => channels::read(channel_id).await.ok().flatten(),
        None => None,
    };
    let Some(channel) = channel.filter(channels::Found::is_text) else {
        return Err(rename_failure());
    };
    let fallback = if ticket.username.is_empty() {
        &ticket.user_id
    } else {
        &ticket.username
    };
    let name = of_ticket(asked, fallback);
    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);

    // Taken before the renaming: Discord allows two in ten minutes for each
    // channel, and the wait must not date the journal.
    let renamed_at = now();
    let reason = translated(&lang, "rename_reason").replace("{user}", actor.username);
    if let Err(error) = channels::rename(&channel.id, &name, &reason).await {
        tracing::error!(%error, "salon du ticket non renommé");
        return Err(rename_failure());
    }

    let renamed = Event::Renamed(&name, renamed_at);
    journal::tell_ticket_event(&engine, &member.guild_id, &ticket, &actor, renamed).await;
    let done = renamed_message(&lang, &name, actor.id).await;
    if let Err(error) = messages::send(&channel.id, &done).await {
        tracing::warn!(%error, "renommage non annoncé dans le ticket");
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::TICKETS);
    Ok(Json(json!({ "success": true, "channelName": name })).into_response())
}

fn translated(lang: &Lang, key: &str) -> String {
    lang.get(&format!("bot.y3_ticket_{key}")).into_owned()
}

/// What the bot says in the ticket once renamed.
// Bot: embeds.ts, `successEmbed`: its foot is always in French.
async fn renamed_message(lang: &Lang, name: &str, actor_id: &str) -> Value {
    let check = Emojis::of_discord().await.draw(":ktb_check:");
    let description = translated(lang, "renamed_desc")
        .replace("{name}", name)
        .replace("{id}", actor_id);
    let foot = Lang::from("fr").get("bot.x11_embeds_footer_assistant");
    let embed = Embed {
        title: format!("{check} {}", translated(lang, "renamed_title")),
        description: Some(description),
        color: journal::SUCCESS,
        fields: Vec::new(),
        footer: Some(foot.into_owned()),
        timestamp: journal::timestamp(now()),
    };
    json!({ "embeds": [embed.written()] })
}

/// Lower-case letters, digits and single dashes: what is left of `text` for a
/// channel's name.
// Bot: ticketService.ts, `sanitizeTicketChannelName`.
fn cleaned(text: &str) -> String {
    let mut name = String::new();
    for letter in text.trim().to_lowercase().chars() {
        let letter = if letter.is_whitespace() || letter == '_' {
            '-'
        } else {
            letter
        };
        let kept = letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        if kept && !(letter == '-' && name.ends_with('-')) {
            name.push(letter);
        }
    }
    let name = name.trim_matches('-');
    name.chars().take(LONGEST_NAME).collect()
}

/// The name of a ticket's channel for what was `asked`, `fallback` when
/// nothing of it can be kept.
// Bot: ticketService.ts, `buildTicketChannelName`.
fn of_ticket(asked: &str, fallback: &str) -> String {
    let mut base = cleaned(asked);
    if base.is_empty() {
        base = cleaned(fallback);
    }
    if base.is_empty() {
        base = "ticket".to_string();
    }
    let name = if base.starts_with("ticket-") {
        base
    } else {
        format!("ticket-{base}")
    };
    name.chars().take(LONGEST_NAME).collect()
}

fn rename_failure() -> Failure {
    let why = t("api.ticket_rename_failed");
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
}
