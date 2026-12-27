//! `GET /tickets/{ticket_id}`: one ticket, and what was said in it. While it
//! goes on its channel is read; once closed, its transcript.
use runique::prelude::{Serialize, serde_json::Value};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    live_conversation::{self, Conversation},
    one_ticket::{ShownTicket, TicketInPath, find_ticket},
};
use crate::{enter, records::transcript_reading::conversation};
use base_discord::server_content::server;
use base_discord_people::{
    identities::account_avatar,
    present_members::{usual_picture, written_accounts},
};
use base_web::response::Failure;
use base_writing::format::{IsoDate, iso_date};
use entities_servers::guild;
use entities_support::{ticket_web_message as written_elsewhere, transcript};
use guild_core::access::InGuild;

const PICTURE: u16 = 128;
/// The reopenings allowed when the server sets no number.
const USUAL_REOPENINGS: f64 = 3.0;

/// A message written outside Discord.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebMessage<'a> {
    id: &'a str,
    ticket_id: &'a str,
    author_id: Option<&'a str>,
    author_name: &'a str,
    author_email: Option<&'a str>,
    is_staff: bool,
    source: &'a str,
    content: &'a str,
    created_at: IsoDate,
}

impl<'a> From<&'a written_elsewhere::Model> for WebMessage<'a> {
    fn from(message: &'a written_elsewhere::Model) -> Self {
        Self {
            id: &message.id,
            ticket_id: &message.ticket_id,
            author_id: message.author_id.as_deref(),
            author_name: &message.author_name,
            author_email: message.author_email.as_deref(),
            is_staff: message.is_staff,
            source: &message.source,
            content: &message.content,
            created_at: IsoDate(message.created_at),
        }
    }
}

/// The ticket, with what is only read for its own page.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TicketInFull<'a> {
    #[serde(flatten)]
    ticket: ShownTicket<'a>,
    web_messages: Vec<WebMessage<'a>>,
    channel_name: Option<String>,
    user_avatar: Option<String>,
    claimed_by_avatar: Option<String>,
    reopen_max: Option<i64>,
}

#[derive(Serialize)]
struct SheetAnswer<'a> {
    ticket: TicketInFull<'a>,
    #[serde(flatten)]
    conversation: Conversation,
}

/// What a closed ticket kept of its conversation.
async fn archived(
    db: &ADb,
    data_id: &str,
    transcript_id: &str,
) -> Result<Option<Conversation>, DbErr> {
    type Row = (
        String,
        Option<String>,
        Option<Value>,
        Option<NaiveDateTime>,
        NaiveDateTime,
    );
    let kept: Option<Row> = transcript::Entity::find_by_id(transcript_id)
        .select_only()
        .columns([
            transcript::Column::Format,
            transcript::Column::Html,
            transcript::Column::Data,
            transcript::Column::EndTime,
            transcript::Column::CreatedAt,
        ])
        .filter(transcript::Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(kept.map(|(format, html, data, end_time, created_at)| {
        let closed = iso_date(end_time.as_ref().unwrap_or(&created_at));
        Conversation::written(conversation(&format, html.as_deref(), data, &closed))
    }))
}

/// How many times the ticket may be reopened: what its type says, else the
/// server; `None` when nothing limits it.
// Bot: ticketQuotaService.ts, `resolveReopenMax`.
async fn most_reopenings(
    db: &ADb,
    guild_id: &str,
    type_id: Option<&str>,
) -> Result<Option<f64>, DbErr> {
    let settings: Option<(bool, i32, Option<Value>)> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketQuotaReopenEnabled,
            guild::Column::TicketQuotaReopenMax,
            guild::Column::TicketTypes,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, of_server, types)) = settings else {
        return Ok(None);
    };
    let whole = |number: f64| Some(number.floor()).filter(|number| *number >= 0.0);
    let of_type = types
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|kind| type_id.is_some() && kind.get("id").and_then(Value::as_str) == type_id)
        .and_then(|kind| whole(kind.get("quotaReopenMax")?.as_f64()?));
    Ok(of_type
        .or_else(|| whole(f64::from(of_server)))
        .or(Some(USUAL_REOPENINGS)))
}

/// The picture of an account, on the server or gone. `None` for who has no
/// Discord account: they wrote from the web or by e-mail.
async fn picture(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: Option<&str>,
) -> Result<Option<String>, DbErr> {
    let is_account = |id: &&str| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    let Some(user_id) = user_id.filter(is_account) else {
        return Ok(None);
    };
    let member = server::member(guild_id, user_id).await.ok();
    if let Some(member) = member.as_deref().and_then(Option::as_ref) {
        let chosen = account_avatar(&member.user, PICTURE);
        return Ok(Some(chosen.unwrap_or_else(|| usual_picture(user_id))));
    }
    let written = written_accounts(db, data_id, &[user_id], PICTURE).await?;
    if written.is_known(user_id) {
        return Ok(written.picture(user_id));
    }
    let account = server::ask_user(user_id).await.ok().flatten();
    let chosen = account.and_then(|account| account_avatar(&account, PICTURE));
    Ok(Some(chosen.unwrap_or_else(|| usual_picture(user_id))))
}

/// `GET /tickets/{ticket_id}`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let data_id = data_id.as_str();
    let guild_id = member.guild_id.as_str();
    let ticket = find_ticket(db, data_id, ticket_id).await?;

    let written = written_elsewhere::Entity::find()
        .filter(written_elsewhere::Column::TicketId.eq(ticket.id.as_str()))
        .order_by_asc(written_elsewhere::Column::CreatedAt)
        .all(db);
    let channel_id = ticket.channel_id.as_deref().or(ticket.thread_id.as_deref());
    let claimed_by = ticket.claimed_by_id.as_deref();
    let read = async {
        tokio::try_join!(
            written,
            most_reopenings(db, guild_id, ticket.ticket_type_id.as_deref()),
            picture(db, guild_id, data_id, Some(&ticket.user_id)),
            picture(db, guild_id, data_id, claimed_by),
        )
    };
    let (read, live) = tokio::join!(read, live_conversation::read(channel_id));
    let (written, reopenings, asker_picture, claimer_picture) = read?;
    let (channel_name, mut conversation) = live;

    let transcript_id = ticket.transcript_id.as_deref();
    if conversation.messages.is_empty()
        && let Some(transcript_id) = transcript_id.filter(|id| !id.is_empty())
        && let Some(archived) = archived(db, data_id, transcript_id).await?
    {
        conversation = archived;
    }
    conversation.add_written_elsewhere(&written);

    Ok(Json(SheetAnswer {
        ticket: TicketInFull {
            ticket: (&ticket).into(),
            web_messages: written.iter().map(WebMessage::from).collect(),
            channel_name,
            user_avatar: asker_picture,
            claimed_by_avatar: claimer_picture,
            reopen_max: reopenings.map(|number| number as i64),
        },
        conversation,
    })
    .into_response())
}
