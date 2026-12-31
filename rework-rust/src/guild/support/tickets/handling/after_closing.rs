//! `POST /tickets/{ticket_id}/archive`, `/restore` and `/delete`: what becomes of a
//! ticket once closed.
// Bot: modules/tickets.ts.
use std::time::Duration;

use runique::{
    prelude::{Serialize, serde_json::json, *},
    translation::{current_lang, t, tf},
};

use super::{
    one_ticket::{Actor, ShownTicket, TicketInPath, not_done},
    ticket_steps::ticket_to_change,
};
use crate::{
    TICKETS,
    cycle::{
        ending::{
            archiving,
            deleting::{self, Leaving},
            restoring,
        },
        finding::home_of,
        staff_work::buttons::is_kept,
    },
    setup::settings::TicketSettings,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::server_part::ServerPart;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::{Failure, succeeded};
use base_writing::format::IsoDate;
use entities_support::ticket::Model;
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
};

/// How the member is named when their session has no name.
const UNNAMED: &str = "Staff";

fn acting(member: &InGuild) -> Actor<'_> {
    let session = &member.session;
    Actor::signed_in(&session.user_id, &session.username, UNNAMED)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Archived<'a> {
    success: bool,
    ticket: ShownTicket<'a>,
    transcript_id: Option<&'a str>,
}

/// `POST /tickets/{ticket_id}/archive`.
pub async fn archive(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let archived = archiving::archive(&engine, ticket, &acting(&member)).await;
    let ticket = archived.map_err(|why| {
        // The bot hides why: its own reasons aren't written for the member.
        tracing::warn!(%why, "ticket non archivé");
        Failure::wrong("api.unexpected_error")
    })?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(Archived {
        success: true,
        ticket: (&ticket).into(),
        transcript_id: ticket.transcript_id.as_deref(),
    })
    .into_response())
}

/// `POST /tickets/{ticket_id}/restore`: a ticket whose channel was deleted comes back
/// from its transcript.
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let settings = TicketSettings::of_server(&engine.db, home_of(&ticket)).await?;
    let settings = settings.ok_or_else(|| {
        let why = t("api.server_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    if let Some(why) = restoring::refusal(&ticket, &settings, &current_lang()) {
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }

    // It takes a while: a page left meanwhile must not leave half a channel.
    let (working, by) = (engine.clone(), member.clone());
    let restored = tokio::spawn(async move {
        let origin = restoring::Origin::Dashboard;
        restoring::restore(&working, ticket, &settings, &acting(&by), origin).await
    });
    let why = match restored.await {
        Ok(Ok(ticket)) => {
            forget_server_at_once(&engine, &member.guild_id).await;
            return Ok(Json(json!({
                "success": true,
                "channelId": ticket.channel_id,
                "restoreCount": ticket.restore_count,
            }))
            .into_response());
        }
        Ok(Err(why)) => why.to_string(),
        Err(error) => error.to_string(),
    };
    tracing::error!(why, "ticket non restauré");
    let why = tf("api.ticket_restore_failed", &[&*t("api.unexpected_error")]);
    Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
}

/// `POST /tickets/{ticket_id}/delete`: its channel goes, its transcript stays. A
/// ticket from the web or a mail has neither, and goes with its messages.
pub async fn delete(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    if is_kept(&ticket) {
        return Err(kept(&ticket));
    }
    let failed = |why| not_done(why, "api.ticket_delete_failed");
    let actor = acting(&member);
    let channel_id = ticket.channel_id.clone().filter(|id| !id.is_empty());
    let Some(channel_id) = channel_id else {
        if ticket.source != "DISCORD" {
            may_delete(&engine, &member).await?;
            deleting::erase(&engine, ticket, &actor)
                .await
                .map_err(failed)?;
            forget_server_at_once(&engine, &member.guild_id).await;
            tell_pages(&member.guild_id, live_updates::TICKETS);
        }
        return Ok(succeeded());
    };
    let leaving = Leaving {
        wait: Duration::from_secs(1),
        says_goodbye: false,
    };
    let removed = deleting::remove_channel(&engine, ticket, &channel_id, &actor, leaving).await;
    let transcript_id = removed.map_err(failed)?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(match transcript_id {
        Some(id) => Json(json!({ "success": true, "transcriptId": id })),
        None => Json(json!({ "success": true })),
    }
    .into_response())
}

/// Nothing is left of what is erased: a role may write in the tickets without that.
async fn may_delete(engine: &AEngine, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(&engine.db, member, TICKETS)
        .await?
        .rights(TICKETS);
    if member.access.can_manage_settings() || rights.can_delete {
        return Ok(());
    }
    let why = t("api.ticket_delete_closed");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// The lock holds from everywhere: it would be of no use if the dashboard went over it.
fn kept(ticket: &Model) -> Failure {
    Failure::Refused(
        StatusCode::LOCKED,
        json!({
            "error": t("api.ticket_deletion_kept"),
            "lockedUntil": ticket.deletion_locked_until.map(IsoDate),
            "lockReason": ticket.deletion_lock_reason,
            "lockedByName": ticket.deletion_locked_by_name,
        }),
    )
}
