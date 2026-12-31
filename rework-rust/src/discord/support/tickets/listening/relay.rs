//! A ticket held in private messages: what its member writes to the bot goes to the thread of
//! the staff, and what the staff writes there goes to the member.
// Bot: ticketService.ts, `relayDmToThread` and `relayThreadToDm`.
use runique::{prelude::*, translation::Lang};
use twilight_model::{channel::Attachment, gateway::payload::incoming::MessageCreate};

use super::{is_under_way, turns};
use crate::TICKETS;
use base_discord::{
    requests::{
        api::HTTP,
        attached_files::AttachedFile,
        messages::{self, Author, Embed, Message, Reply},
    },
    server_content::server,
};
use discord_shared::{checks::failures::Failed, language::said, server::servers::ran_lately};
use entities_support::ticket::{Entity, Model, TicketStatus};
use guild_tickets::{
    cycle::{
        channel::ticket_channel, embed, failure, finding::home_of, limits::panel_types::Mode,
        tell_member,
    },
    records::journal,
};

/// The most a server takes, whatever its boosts.
const HEAVIEST_FILES: u64 = 100 * 1024 * 1024;

/// From the member to the thread of their last ticket, marked once it is there.
pub async fn to_thread(engine: &AEngine, message: &MessageCreate) -> Result<(), Failed> {
    let db = &engine.db;
    let user_id = message.author.id.to_string();
    let ticket = search!(Entity =>
        UserId eq user_id, Mode eq Mode::Private.name(),
        Status in ([TicketStatus::Open, TicketStatus::Claimed]),
        ThreadId not_null, desc CreatedAt)
    .first(db)
    .await?;
    let Some(ticket) = ticket else {
        return Ok(());
    };
    let home = home_of(&ticket);
    if !ran_lately(engine, home, TICKETS).await? {
        return Ok(());
    }
    let thread = match ticket.thread_id.as_deref() {
        Some(thread_id) => ticket_channel::read(thread_id).await,
        None => None,
    };
    let Some(thread) = thread.filter(|thread| thread.is_thread()) else {
        return Ok(());
    };

    let lang = journal::spoken(engine, home).await;
    let author = if ticket.is_anonymous {
        said(lang, "y3_ticket_anonymous_member")
    } else {
        message.author.name.clone()
    };
    let relayed = relayed(message, author, None, lang).await?;
    messages::post_or_why(&thread.id, &relayed).await?;
    // Posted by the bot, it isn't seen as a message of the member.
    let noted = turns::member_was_relayed(db, &ticket, message).await;
    turns::tell(&ticket, message);
    let (conversation, id) = (message.channel_id.to_string(), message.id.to_string());
    if let Err(refusal) = messages::react(&conversation, &id, "✅").await {
        let why = refusal.in_full();
        tracing::warn!(why, ticket_id = %ticket.id, "message relayé non marqué");
    }
    Ok(noted?)
}

/// From the thread `channel_id` to the member. Any other ticket is left alone.
pub async fn to_member(
    engine: &AEngine,
    ticket: &Model,
    message: &MessageCreate,
    channel_id: &str,
) -> Result<(), Failed> {
    let is_theirs = ticket.mode == Mode::Private.name()
        && ticket.thread_id.as_deref() == Some(channel_id)
        && is_under_way(ticket);
    if !is_theirs {
        return Ok(());
    }
    let home = home_of(ticket);
    let lang = journal::spoken(engine, home).await;
    let sent = send_to_member(ticket, message, lang).await;
    if sent.is_err() {
        // Bot: only the logs knew, and the staff waited for an answer to a message the
        // member never got.
        let told = failure(
            said(lang, "y3_ticket_relay_failed_title"),
            said(lang, "y3_ticket_relay_failed_desc"),
        );
        let told = Message {
            reply_to: Some(Reply {
                message_id: message.id.to_string(),
                must_exist: false,
            }),
            ..Message::embed(told.await)
        };
        ticket_channel::post(channel_id, &told).await;
    }
    sent
}

async fn send_to_member(ticket: &Model, message: &MessageCreate, lang: Lang) -> Result<(), Failed> {
    let home = home_of(ticket);
    let known = server::server(home).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let server_name = known.map_or_else(
        || said(lang, "y3_ticket_server_fallback"),
        |server| server.name.clone(),
    );
    let author = format!("{} · {server_name}", message.author.name);
    let footer = format!("Ticket: {}", ticket.reason);
    let relayed = relayed(message, author, Some(footer), lang).await?;
    tell_member(home, &lang, &ticket.user_id, relayed).await?;
    Ok(())
}

/// The message as the other side reads it. It notifies nobody.
async fn relayed(
    message: &MessageCreate,
    author: String,
    footer: Option<String>,
    lang: Lang,
) -> Result<Message, Failed> {
    let description = if message.content.is_empty() {
        said(lang, "y3_ticket_attachment")
    } else {
        message.content.clone()
    };
    let files = downloaded(&message.attachments).await?;
    Ok(Message {
        // Bot: turned into containers, which name no file: Discord didn't show them.
        keeps_embeds: !files.is_empty(),
        files,
        ..Message::embed(Embed {
            author: Some(Author {
                name: author,
                url: None,
            }),
            footer,
            ..embed(String::new(), description, journal::PRIMARY)
        })
    })
}

/// All the files, or none: a message without one of them would mislead.
async fn downloaded(files: &[Attachment]) -> Result<Vec<AttachedFile>, Failed> {
    let size: u64 = files.iter().map(|file| file.size).sum();
    if size > HEAVIEST_FILES {
        return Err(Failed::Undelivered("pièces jointes trop lourdes"));
    }
    let mut downloaded = Vec::with_capacity(files.len());
    for file in files {
        let content = async {
            let answer = HTTP.get(&file.url).send().await?.error_for_status()?;
            answer.bytes().await
        };
        let content = content.await.map_err(|error| {
            let error = error.without_url();
            tracing::warn!(%error, "pièce jointe d'un ticket non recopiée");
            Failed::Undelivered("pièce jointe illisible")
        })?;
        downloaded.push(AttachedFile {
            name: file.filename.clone(),
            content,
        });
    }
    Ok(downloaded)
}
