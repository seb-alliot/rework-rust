//! A message in a ticket, or written to the bot in private.
use runique::prelude::*;
use twilight_model::gateway::{event::Event, payload::incoming::MessageCreate};

use super::{relay, taken_by_answering, turns};
use crate::{
    TICKETS, channels_without_ticket::may_hold_ticket, opening::questions, ticket_here::TicketHere,
};
use base_discord::{DiscordError, rights::permissions::ADMINISTRATOR, server_content::server};
use discord_shared::{checks::failures::Failed, module::Heard, server::servers::ran_lately};
use guild_tickets::cycle::finding;

/// Who writes in a ticket.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Author {
    /// Who opened it.
    Opener,
    /// Someone who handles it.
    Staff,
    /// Someone let in, who neither asks nor answers.
    Guest,
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageCreate(message) = &heard.event else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let engine = &heard.engine;
    // An answer to a question of the ticket is a message of the ticket all the same.
    questions::take_answer(engine, message).await;
    match &heard.guild_id {
        Some(guild_id) => in_server(engine, guild_id, message).await,
        None => relay::to_thread(engine, message).await,
    }
}

async fn in_server(
    engine: &AEngine,
    guild_id: &str,
    message: &MessageCreate,
) -> Result<(), Failed> {
    let db = &engine.db;
    let channel_id = message.channel_id.to_string();
    if !may_hold_ticket(db, &channel_id).await? {
        return Ok(());
    }
    let Some(ticket) = finding::in_channel(db, guild_id, &channel_id).await? else {
        return Ok(());
    };
    if !ran_lately(engine, finding::home_of(&ticket), TICKETS).await? {
        return Ok(());
    }
    let Some(here) = TicketHere::seen_from(db, guild_id, ticket).await? else {
        return Ok(());
    };
    // What the member is owed doesn't depend on what is noted of the message.
    let followed = follow(engine, guild_id, &here, message).await;
    relay::to_member(engine, &here.ticket, message, &channel_id).await?;
    followed
}

/// Whose turn it is to answer, and who takes the ticket by answering.
async fn follow(
    engine: &AEngine,
    guild_id: &str,
    here: &TicketHere,
    message: &MessageCreate,
) -> Result<(), Failed> {
    let role_ids = role_ids_of(message);
    let author = author_of(guild_id, here, message, &role_ids).await;
    turns::note(&engine.db, &here.ticket, message, author).await?;
    if author == Author::Staff {
        taken_by_answering::take(engine, here, message, &role_ids).await?;
    }
    Ok(())
}

fn role_ids_of(message: &MessageCreate) -> Vec<String> {
    let member = message.member.as_ref();
    let roles = member.into_iter().flat_map(|member| &member.roles);
    roles.map(ToString::to_string).collect()
}

async fn author_of(
    guild_id: &str,
    here: &TicketHere,
    message: &MessageCreate,
    role_ids: &[String],
) -> Author {
    let author_id = message.author.id.to_string();
    if here.ticket.user_id == author_id {
        return Author::Opener;
    }
    // Discord is only asked about who has none of the roles.
    let is_staff = here.is_handled_by(role_ids, false)
        || administers(guild_id, &author_id)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id, "droits de l'auteur d'un message illisibles");
                false
            });
    if is_staff {
        Author::Staff
    } else {
        Author::Guest
    }
}

async fn administers(guild_id: &str, user_id: &str) -> Result<bool, DiscordError> {
    let server = server::server(guild_id).await?;
    let member = server::member(guild_id, user_id).await?;
    let known = (*server).as_ref().zip((*member).as_ref());
    Ok(known.is_some_and(|(server, member)| server.grants(member, ADMINISTRATOR)))
}
