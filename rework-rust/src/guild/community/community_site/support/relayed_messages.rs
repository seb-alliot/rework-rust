//! What a member answers from the site in the channel of their ticket, or of
//! their application: `POST /api/site/{site_id}/tickets/{ticket_id}/messages`
//! and `…/applications/{application_id}/messages`. The bot posts it under
//! their name, and the staff answers from Discord as usual.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::audience::visitors::{SentBody, Viewer, Visit, a_minute};
use base_database::{data_server::data_server_of, db::now};
use base_discord::{
    requests::messages::{self, Author, Embed, Message},
    server_content::channels::to_write_in,
};
use base_web::response::Failure;
use base_writing::{
    format::{is_row_id, iso_date},
    sent_values::cut_text,
};
use entities_questionnaires::recruitment_candidature::{self as application, CandidatureStatus};
use entities_support::ticket::{self, TicketStatus};

const LONGEST: usize = 3_800;
const BLURPLE: u32 = 0x58_65_F2;
/// The bot knows a message of the site by it: not translated.
pub(crate) const SENT_FROM_SITE: &str = "Envoyé depuis le site";

static TO_TICKETS: LazyLock<RateLimiter> = LazyLock::new(|| a_minute(20));
static TO_APPLICATIONS: LazyLock<RateLimiter> = LazyLock::new(|| a_minute(20));

#[derive(Deserialize)]
pub struct TicketInPath {
    ticket_id: String,
}

#[derive(Deserialize)]
pub struct ApplicationInPath {
    application_id: String,
}

/// `POST …/tickets/{ticket_id}/messages`: `{ content }`.
pub async fn answer_ticket(
    visit: Visit,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = visit.signed_in().await?;
    visit.slow_down(&TO_TICKETS, &viewer.user_id)?;
    let db = visit.db();
    let data_id = data_server_of(db, &visit.site.guild_id, ticket::Entity).await;
    let ticket = if is_row_id(&ticket_id) {
        search!(ticket::Entity =>
            Id eq ticket_id, GuildId eq data_id, UserId eq viewer.user_id.as_str())
        .first(db)
        .await?
    } else {
        None
    };
    let is_active = |ticket: &ticket::Model| {
        matches!(
            ticket.status,
            TicketStatus::Pending
                | TicketStatus::Queued
                | TicketStatus::Open
                | TicketStatus::Claimed
        )
    };
    let ticket = ticket.filter(is_active).ok_or_else(|| visit.not_found())?;
    let content = content_of(&visit, &sent)?;
    let channel_id = ticket.thread_id.as_deref().or(ticket.channel_id.as_deref());
    post(&visit, &viewer, channel_id, content).await?;

    // The bot posted it: without this, the delays of the support would count
    // it as an answer of the staff.
    let spoke = ticket::ActiveModel {
        id: Set(ticket.id),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    };
    spoke.update(db).await?;
    Ok(done())
}

/// `POST …/applications/{application_id}/messages`: `{ content }`. Once the
/// staff decided, its channel is theirs alone.
pub async fn answer_application(
    visit: Visit,
    Path(ApplicationInPath { application_id }): Path<ApplicationInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = visit.signed_in().await?;
    visit.slow_down(&TO_APPLICATIONS, &viewer.user_id)?;
    let db = visit.db();
    let data_id = data_server_of(db, &visit.site.guild_id, application::Entity).await;
    let application = if is_row_id(&application_id) {
        search!(application::Entity =>
            Id eq application_id, GuildId eq data_id, DiscordId eq viewer.user_id.as_str())
        .first(db)
        .await?
    } else {
        None
    };
    let channel_id = application
        .filter(|application| {
            matches!(
                application.status,
                CandidatureStatus::Pending | CandidatureStatus::Oral
            )
        })
        .and_then(|application| application.ticket_channel_id)
        .ok_or_else(|| visit.not_found())?;
    let content = content_of(&visit, &sent)?;
    post(&visit, &viewer, Some(&channel_id), content).await?;
    Ok(done())
}

fn content_of<'a>(visit: &Visit, sent: &'a Value) -> Result<&'a str, Failure> {
    let content = cut_text(sent["content"].as_str().unwrap_or_default().trim(), LONGEST);
    if content.is_empty() {
        Err(visit.refused(StatusCode::BAD_REQUEST, "site_form_required"))
    } else {
        Ok(content)
    }
}

/// Posts `content` in a channel of the server, without notifying anyone.
/// Refused for a conversation held elsewhere: in private, on a staff server.
async fn post(
    visit: &Visit,
    viewer: &Viewer,
    channel_id: Option<&str>,
    content: &str,
) -> Result<(), Failure> {
    let elsewhere = || visit.refused(StatusCode::CONFLICT, "site_ticket_offsite");
    let channel_id = channel_id.ok_or_else(elsewhere)?;
    let guild_id = &visit.site.guild_id;
    match to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err(elsewhere()),
        Err(error) => {
            tracing::warn!(%error, %guild_id, channel_id, "salon du membre illisible");
            return Err(elsewhere());
        }
    }
    let mut message = Message::embed(Embed {
        author: Some(Author {
            name: viewer.name.clone(),
            url: None,
        }),
        description: Some(content.to_string()),
        color: BLURPLE,
        footer: Some(SENT_FROM_SITE.to_string()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    });
    message.content = Some(format!("<@{}>", viewer.user_id));
    messages::post(channel_id, &message)
        .await
        .map_err(|error| {
            tracing::warn!(%error, %guild_id, channel_id, "message du site non relayé");
            elsewhere()
        })?;
    Ok(())
}

fn done() -> Response {
    (StatusCode::CREATED, Json(json!({ "ok": true }))).into_response()
}
