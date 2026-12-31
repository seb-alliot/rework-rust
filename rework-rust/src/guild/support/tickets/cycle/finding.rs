//! The ticket meant by a button or a channel, and the server it lives by. Inside a network
//! its row carries the main server, whichever one it was opened on; a ticket kept on the
//! server of the staff carries the one it was opened from.
use runique::prelude::*;

use base_database::data_server::data_server_of;
use entities_support::ticket::{Entity, Model};

/// The server the ticket was opened on: its settings, its language, its members and its
/// roles are the ticket's. `guild_id` only says whose rows it is among.
pub fn home_of(ticket: &Model) -> &str {
    let opened_on = ticket.origin_guild_id.as_deref();
    let opened_on = opened_on.filter(|id| !id.is_empty());
    opened_on.unwrap_or(&ticket.guild_id)
}

/// The ticket `ticket_id`, when it is handled from the server `guild_id`.
// Bot: ticketService.ts, `handleTicketButton`, which compared `guildId` alone: every button
// refused on a server joined to a network, and on the one of the staff.
pub async fn by_id(db: &ADb, guild_id: &str, ticket_id: &str) -> Result<Option<Model>, DbErr> {
    let ticket = search!(Entity => Id eq ticket_id).first(db).await?;
    let Some(ticket) = ticket else {
        return Ok(None);
    };
    let is_here = home_of(&ticket) == guild_id
        || is_kept_on(&ticket, guild_id)
        || ticket.origin_guild_id.is_none()
            && data_server_of(db, guild_id, Entity).await == ticket.guild_id;
    Ok(is_here.then(|| seen_from(ticket, guild_id)))
}

/// The ticket whose channel or thread this is, whatever became of it. The channel is one of
/// the server `guild_id`, which Discord said.
pub async fn in_channel(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
) -> Result<Option<Model>, DbErr> {
    let ticket = search!(Entity => or(ChannelId eq channel_id, ThreadId eq channel_id))
        .first(db)
        .await?;
    Ok(ticket.map(|ticket| seen_from(ticket, guild_id)))
}

/// Whether the ticket is kept on `guild_id`, the server of the staff.
fn is_kept_on(ticket: &Model, guild_id: &str) -> bool {
    ticket.staff_server_guild_id.as_deref() == Some(guild_id)
}

/// The old tickets don't say where they were opened: where they are handled tells it, unless
/// that is the server of the staff. Not written.
fn seen_from(mut ticket: Model, guild_id: &str) -> Model {
    if ticket.origin_guild_id.is_none() && !is_kept_on(&ticket, guild_id) {
        ticket.origin_guild_id = Some(guild_id.to_string());
    }
    ticket
}
