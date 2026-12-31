//! A ticket nobody has is taken by the first of the staff who answers in it, on the servers
//! that ask for it. Taking over the one of somebody else stays a choice, made by its button.
// Bot: ticketService.ts, `autoClaimTicketOnStaffMessage`.
use runique::prelude::*;
use twilight_model::gateway::payload::incoming::MessageCreate;

use crate::ticket_here::TicketHere;
use discord_shared::language::{said, said_with};
use entities_support::ticket::TicketStatus;
use guild_tickets::{
    cycle::{Actor, finding::home_of, limits::quotas, staff_work::claiming, success},
    records::journal::{self, Event},
};

/// Takes it in the name of who wrote `message`, one of its staff who has these roles.
pub async fn take(
    engine: &AEngine,
    here: &TicketHere,
    message: &MessageCreate,
    role_ids: &[String],
) -> Result<(), DbErr> {
    let TicketHere {
        ticket, settings, ..
    } = here;
    if ticket.status != TicketStatus::Open || !settings.ticket_auto_claim_on_reply {
        return Ok(());
    }
    let user_id = message.author.id.to_string();
    let db = &engine.db;
    let load = quotas::full_load(db, &ticket.guild_id, &user_id, role_ids, settings).await?;
    // Their message stays: only the ticket isn't theirs.
    if load.is_some_and(|load| load.is_blocking) {
        return Ok(());
    }

    let lang = journal::spoken(engine, home_of(ticket)).await;
    let actor = Actor {
        id: &user_id,
        username: &message.author.name,
    };
    let Some(taken) = claiming::take(engine, ticket, settings, &lang, &actor).await? else {
        return Ok(());
    };
    let told = success(
        said(lang, "y3_ticket_auto_claimed_title"),
        said_with(lang, "y3_ticket_auto_claimed_desc", &[("id", &user_id)]),
    )
    .await;
    claiming::tell_in_channel(&taken, settings, &lang, &actor, told, Some(&user_id)).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &taken, &actor, Event::Claimed).await;
    Ok(())
}
