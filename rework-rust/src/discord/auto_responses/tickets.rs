//! Closing the ticket a message was written in.
use runique::prelude::*;

use super::messages::Triggered;
use entities_support::ticket::{Entity, TicketStatus};
use guild_core::network::data_server_of;
use guild_tickets::cycle::{Actor, closing};

/// Closes the ticket of this channel or of this thread, taken in charge or not, for the
/// author of the message; nothing elsewhere.
pub async fn close(triggered: &Triggered<'_>) -> Result<(), DbErr> {
    let db = &triggered.engine.db;
    let data_id = data_server_of(db, triggered.guild_id, Entity).await;
    let channel_id = triggered.channel_id.as_str();
    let ticket = search!(
        Entity =>
        GuildId eq data_id,
        Status in [TicketStatus::Open, TicketStatus::Claimed],
        or(ChannelId eq channel_id, ThreadId eq channel_id)
    )
    .first(db)
    .await?;
    let Some(ticket) = ticket else {
        return Ok(());
    };
    let actor = Actor {
        id: &triggered.user_id,
        username: &triggered.message.author.name,
    };
    closing::close(triggered.engine, &ticket.id, &actor).await?;
    Ok(())
}
