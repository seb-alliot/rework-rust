//! `POST /tickets/{ticket_id}/message`: the staff answers from the dashboard, as it would
//! in the channel: signed, under its name or the one of a team.
pub mod on_discord;

// Bot: modules/tickets.ts; ticketService.ts, `postStaffMessage`.
use runique::prelude::Serialize;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{
    one_ticket::{TicketInPath, not_done},
    ticket_steps::ticket_to_change,
};
use crate::cycle::{NotDone, finding::home_of, ready_texts::Place};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::Mentions,
    server_content::{channels, server},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::IsoDate,
    sent_values::{length, text},
};
use entities_support::{
    ticket::{self, Model},
    ticket_web_message as outside,
};
use guild_core::access::{InGuild, Own};
use on_discord::{Answer as Answered, as_bot, as_staff, profile};

/// Shorter than what Discord takes: a name put before has its part.
const LONGEST: usize = 1800;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Staff";

const FAILED: &str = "api.ticket_message_failed";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub avatar: String,
    pub bot: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    pub id: String,
    pub author: Author,
    pub content: String,
    pub created_at: IsoDate,
}

#[derive(Serialize)]
struct Answer {
    success: bool,
    message: Sent,
}

/// `POST /tickets/{ticket_id}/message`, with a `content` and the `profileId` of a team.
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    let written = text(sent.get("content"));
    let content = written.trim();
    if content.is_empty() {
        return Err(refused(&t("api.ticket_message_required")));
    }
    if length(written) > LONGEST {
        let longest = LONGEST.to_string();
        return Err(refused(&tf("api.ticket_message_too_long", &[&*longest])));
    }
    let Some(channel_id) = ticket.channel_id.as_deref().filter(|id| !id.is_empty()) else {
        let message = keep_answer(&engine.db, &member, &ticket, content).await?;
        return Ok(answer(message));
    };

    let failed = |error: DiscordError| not_done(NotDone::from(error), FAILED);
    let channel = channels::read(channel_id).await.map_err(failed)?;
    let channel = channel.filter(channels::Found::is_text);
    let on_server = channel
        .as_ref()
        .and_then(|channel| channel.guild_id.clone());
    let Some(guild_id) = on_server else {
        return Err(refused(&t("api.ticket_channel_not_found")));
    };
    let profile = match text(sent.get("profileId")) {
        "" => None,
        id => {
            let profile = profile(&engine.db, home_of(&ticket), id).await?;
            let missing = || refused(&t("api.ticket_reply_profile_not_found"));
            Some(profile.ok_or_else(missing)?)
        }
    };

    let staff = server::member(&guild_id, &member.session.user_id).await;
    let staff = staff.map_err(failed)?;
    let answered = match &*staff {
        Some(staff) => {
            let place = Place {
                guild_id: &guild_id,
                channel_id,
                server_name: &server_name(&guild_id).await,
            };
            let answered = Answered {
                content,
                place: &place,
                parent_id: None,
                profile,
                notified: Mentions::Closed,
            };
            as_staff(&engine, &ticket, staff, answered).await
        }
        None => as_bot(&member, channel_id, profile.is_some(), content).await,
    };
    let message = answered.map_err(|why| not_done(why, FAILED))?;
    count_answer(&engine.db, &ticket, &member.session.user_id).await;
    Ok(answer(message))
}

fn answer(message: Sent) -> Response {
    Json(Answer {
        success: true,
        message,
    })
    .into_response()
}

async fn server_name(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or_else(String::new, |server| server.name.clone())
}

/// A ticket from the web or a mail has no channel: the answer is read on its page.
async fn keep_answer(
    db: &ADb,
    member: &InGuild,
    ticket: &Model,
    content: &str,
) -> Result<Sent, Failure> {
    let (user_id, name) = (&member.session.user_id, &member.session.username);
    let name = if name.is_empty() { UNNAMED } else { name };
    let saved = outside::ActiveModel {
        ticket_id: Set(ticket.id.clone()),
        author_id: Set(Some(user_id.clone())),
        author_name: Set(name.to_string()),
        is_staff: Set(true),
        source: Set("DASHBOARD".to_string()),
        content: Set(content.to_string()),
        ..<outside::ActiveModel as Default>::default()
    };
    let saved = saved.insert(db).await?;
    count_answer(db, ticket, user_id).await;
    Ok(Sent {
        id: saved.id,
        author: Author {
            id: user_id.clone(),
            username: name.to_string(),
            display_name: name.to_string(),
            avatar: String::new(),
            bot: false,
        },
        content: saved.content,
        created_at: IsoDate(saved.created_at),
    })
}

/// Whose turn it is to speak, and how long the first answer took. The answer is sent: a
/// failure is only logged.
pub async fn count_answer(db: &ADb, ticket: &Model, user_id: &str) {
    let now = now();
    let mut answered = ticket::ActiveModel {
        last_staff_message_at: Set(Some(now)),
        updated_at: Set(now),
        ..<ticket::ActiveModel as Default>::default()
    };
    if ticket.first_response_at.is_none() {
        answered.first_response_at = Set(Some(now));
        answered.first_responder_id = Set(Some(user_id.to_string()));
    }
    let counted = ticket::Entity::update_many()
        .set(answered)
        .filter(ticket::Column::Id.eq(ticket.id.as_str()))
        .exec(db)
        .await;
    if let Err(error) = counted {
        tracing::warn!(%error, "réponse du staff non comptée");
    }
}
