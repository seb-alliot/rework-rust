//! `POST /api/site/{site_id}/tickets`: a member opens a ticket from the site,
//! by the rules of the panel on Discord. The staff answers there as usual.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    audience::visitors::{SentBody, Visit},
    support::relayed_messages::SENT_FROM_SITE,
};
use base_database::{data_server::data_server, db::create_or_change};
use base_redis::shared_with_bot::forget_key;
use base_web::{limits::rate_limiter, response::Failure};
use base_writing::sent_values::cut_text;
use entities_websites::site_ticket_link as link;
use guild_core::public_page::runs;
use guild_tickets::cycle::{
    Actor,
    opening::{NotOpened, Wanted, open_for, refused_now},
};

const LONGEST_SUBJECT: usize = 100;
const LONGEST_MESSAGE: usize = 3_800;
const LONGEST_TYPE: usize = 64;

/// Three in ten minutes, on all the sites together.
static OPENED: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(3, 600));

/// `{ typeId, subject, message }`; without a known type, the first one.
pub async fn open(visit: Visit, SentBody(sent): SentBody) -> Result<Response, Failure> {
    let member = visit.member().await?;
    let (engine, guild_id) = (&visit.engine, visit.site.guild_id.as_str());
    if !runs(&engine.db, guild_id, "tickets").await? {
        return Err(visit.refused(StatusCode::FORBIDDEN, "site_ticket_disabled"));
    }
    visit.slow_down(&OPENED, &member.user_id)?;
    let subject = written(&sent, "subject", LONGEST_SUBJECT);
    let message = written(&sent, "message", LONGEST_MESSAGE);
    let (Some(subject), Some(message)) = (subject, message) else {
        return Err(visit.refused(StatusCode::BAD_REQUEST, "site_form_required"));
    };
    if let Some(why) = refused_now(engine, guild_id).await? {
        return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
    }

    let user = Actor {
        id: &member.user_id,
        username: &member.username,
    };
    let wanted = Wanted {
        type_id: written(&sent, "typeId", LONGEST_TYPE),
        subject,
        description: &format!("{message}\n\n-# {SENT_FROM_SITE}"),
    };
    let ticket_id = open_for(engine, guild_id, user, wanted)
        .await
        .map_err(|refusal| told(&visit, refusal))?;
    // The ticket is open: without its link, the member is only told less of it.
    if let Err(error) = follow(engine, guild_id, &member.user_id, &ticket_id).await {
        tracing::warn!(%error, guild_id, ticket_id, "ticket du site non suivi");
    }
    let opened = Json(json!({ "ok": true, "id": ticket_id }));
    Ok((StatusCode::CREATED, opened).into_response())
}

/// What the form holds under `name`, `None` when it is empty.
fn written<'a>(sent: &'a Value, name: &str, longest: usize) -> Option<&'a str> {
    let text = sent.get(name)?.as_str()?.trim();
    Some(cut_text(text, longest)).filter(|text| !text.is_empty())
}

fn told(visit: &Visit, refusal: NotOpened) -> Failure {
    let (key, own_words) = match refusal {
        NotOpened::KeptOut(reason) => ("site_ticket_blacklisted", reason),
        NotOpened::Quota => ("site_ticket_quota", None),
        NotOpened::Pending => ("site_ticket_pending", None),
        NotOpened::Busy => ("site_ticket_busy", None),
        NotOpened::Failed(why) => {
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            return match why {
                Some(why) => Failure::refused(status, &why),
                None => visit.refused(status, "site_ticket_failed"),
            };
        }
    };
    match own_words {
        Some(reason) => Failure::refused(StatusCode::CONFLICT, &reason),
        None => visit.refused(StatusCode::CONFLICT, key),
    }
}

/// Keeps that the ticket came from the site: the bot then tells the member in
/// private when the staff answers.
async fn follow(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    ticket_id: &str,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let row = link::ActiveModel {
        ticket_id: Set(ticket_id.to_string()),
        guild_id: Set(data_server(db, guild_id).await),
        user_id: Set(user_id.to_string()),
        ..Default::default()
    };
    create_or_change(db, row, &[link::Column::TicketId]).await?;
    forget_key(engine, &format!("guild:{guild_id}:site-ticket-channels")).await;
    Ok(())
}
