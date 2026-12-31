//! `POST /tickets/{ticket_id}/claim`, `/transfer`, `/close` and `/reopen`: what the
//! buttons of the ticket do on Discord, from the dashboard.
// Bot: modules/tickets.ts.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::one_ticket::{Actor, TicketInPath, find_ticket, not_done, ticket_alone};
use crate::{
    cycle::{
        NotDone,
        ending::{closing, reopening},
        staff_work::{claiming, transferring},
    },
    enter_to_write,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_support::ticket::Model;
use guild_core::access::{InGuild, Own};

/// The member signed in, named by their identifier when their session has no name.
pub(super) fn acting(member: &InGuild) -> Actor<'_> {
    let user_id = &member.session.user_id;
    Actor::signed_in(user_id, &member.session.username, user_id)
}

/// The ticket the member may act on.
pub(super) async fn ticket_to_change(
    engine: &AEngine,
    member: &InGuild,
    ticket_id: String,
) -> Result<Model, Failure> {
    let data_id = enter_to_write(&engine.db, member).await?;
    find_ticket(&engine.db, &data_id, ticket_id).await
}

/// `POST /tickets/{ticket_id}/claim`.
pub async fn claim(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let is_admin = member.access.can_manage_settings();
    let claimed = claiming::claim(&engine, ticket, &acting(&member), is_admin).await;
    let ticket = claimed.map_err(|why| not_done(why, "api.ticket_claim_failed"))?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(ticket_alone(&ticket))
}

/// `POST /tickets/{ticket_id}/transfer`, with a `typeId` and a `reason`: to another
/// kind of ticket, whose team takes over.
pub async fn transfer(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let type_id = sent["typeId"].as_str().unwrap_or_default();
    let reason = sent["reason"].as_str().unwrap_or_default();
    let actor = acting(&member);
    let passed = transferring::transfer(&engine, ticket, type_id, &actor, reason).await;
    let passed = passed.map_err(|why| not_done(why, "api.ticket_transfer_failed"))?;
    let Some(ticket) = passed else {
        let why = t("api.ticket_type_unknown");
        return Err(Failure::wrong_saying(&why));
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(ticket_alone(&ticket))
}

/// `POST /tickets/{ticket_id}/close`. Answers `null` for a ticket gone meanwhile.
pub async fn close(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let closed = closing::close(&engine, &ticket.id, &acting(&member)).await;
    let closed =
        closed.map_err(|error| not_done(NotDone::from(error), "api.ticket_step_failed"))?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(match closed {
        Some(ticket) => ticket_alone(&ticket),
        None => Json(Value::Null).into_response(),
    })
}

/// `POST /tickets/{ticket_id}/reopen`.
pub async fn reopen(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let opened = reopening::reopen(&engine, ticket, &acting(&member)).await;
    let ticket = opened.map_err(|why| not_done(why, "api.ticket_step_failed"))?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(ticket_alone(&ticket))
}
