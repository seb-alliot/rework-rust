//! `POST /tickets/{ticket_id}/approve` and `/reject`: a request that waits for the staff
//! before it becomes a ticket.
// Bot: modules/ticketHelpdesk.ts.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{one_ticket::TicketInPath, ticket_steps::acting};
use crate::{
    cycle::{NotDone, review},
    enter_to_write,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_support::ticket::{Entity, Model, TicketStatus};
use guild_core::{
    access::{InGuild, Own},
    journal::note_by_hand,
};

const JOURNAL: &str = "Tickets";

const LONGEST_REASON: usize = 500;

/// The request, still waiting.
async fn waiting(engine: &AEngine, member: &InGuild, ticket_id: String) -> Result<Model, Failure> {
    let data_id = enter_to_write(&engine.db, member).await?;
    let ticket = search!(Entity => Id eq ticket_id, GuildId eq data_id)
        .first(&engine.db)
        .await?;
    let refused = |status, key: &str| Failure::refused(status, &t(key));
    match ticket {
        None => Err(refused(
            StatusCode::NOT_FOUND,
            "api.ticket_request_not_found",
        )),
        Some(ticket) if ticket.status != TicketStatus::Pending => {
            Err(refused(StatusCode::CONFLICT, "api.ticket_request_handled"))
        }
        Some(ticket) => Ok(ticket),
    }
}

/// `POST /tickets/{ticket_id}/approve`.
pub async fn approve(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = waiting(&engine, &member, ticket_id).await?;
    let request_id = ticket.id.clone();
    let details = format!(
        "Demande de {} validée depuis le dashboard.",
        ticket.username
    );
    let reviewer = acting(&member);
    // A ticket opens there, channel and messages: left halfway, it would be lost.
    let approved = Box::pin(review::approve(
        &engine,
        &member.guild_id,
        ticket,
        &reviewer,
    ))
    .await;
    let approved = approved.map_err(conflict)?;
    note_by_hand(
        &engine.db,
        &member,
        JOURNAL,
        "Demande de ticket validée",
        &details,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let ticket_id = approved.ticket.map_or(request_id, |ticket| ticket.id);
    Ok(
        Json(json!({ "ok": true, "message": approved.told, "ticketId": ticket_id }))
            .into_response(),
    )
}

/// `POST /tickets/{ticket_id}/reject`, with a `reason` the member reads.
pub async fn reject(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let ticket = waiting(&engine, &member, ticket_id).await?;
    let reason = cut_text(text(sent.get("reason")).trim(), LONGEST_REASON);
    let reason = Some(reason).filter(|reason| !reason.is_empty());
    let because = reason.map_or_else(String::new, |reason| format!(" : {reason}"));
    let username = &ticket.username;
    let details = format!("Demande de {username} refusée depuis le dashboard{because}.");
    let actor = acting(&member);
    let rejected = review::reject(&engine, &member.guild_id, ticket, &actor, reason);
    rejected.await.map_err(conflict)?;
    note_by_hand(
        &engine.db,
        &member,
        JOURNAL,
        "Demande de ticket refusée",
        &details,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Why the request stays as it was. The texts are written for Discord: the emoji they
/// start with goes.
fn conflict(why: NotDone) -> Failure {
    let why = match why {
        NotDone::Refused(why) => why,
        NotDone::Failed(why) => {
            tracing::error!(%why, "demande de ticket non traitée");
            t("bot.y3_ticket_create_failed_config").into_owned()
        }
    };
    let is_mark =
        |letter: char| matches!(letter, '❌' | '⚠' | '\u{fe0f}') || letter.is_whitespace();
    Failure::refused(StatusCode::CONFLICT, why.trim_start_matches(is_mark))
}
