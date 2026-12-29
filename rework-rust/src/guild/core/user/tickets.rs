//! `/api/user/me/tickets`: the tickets a member opened, on whichever server, what was
//! said in one, and their answer. Only their own: what the staff says among itself in the
//! channel isn't given.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use super::guilds;
use base_auth::signed_in::SignedIn;
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Message, Page},
    server_content::server,
};
use base_discord_people::identities;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{IsoDate, is_row_id},
    sent_values::{cut_text, date_in},
};
use entities_support::{ticket, ticket_web_message as written};

const LISTED: u64 = 100;
const ICON: u16 = 64;
/// The messages read in the channel.
const READ_ON_DISCORD: u8 = 40;
const LONGEST_REPLY: usize = 1800;
const LONGEST_MESSAGE: usize = 2000;
/// Who has no name is called so.
const UNNAMED: &str = "Membre";
/// Written on the site by the member.
const FROM_SITE: &str = "WEB";
const FROM_DISCORD: &str = "DISCORD";

#[derive(Deserialize)]
pub struct TicketInPath {
    ticket_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedTicket<'a> {
    id: &'a str,
    guild_id: &'a str,
    guild_name: &'a str,
    guild_icon_url: Option<String>,
    reason: &'a str,
    description: &'a str,
    status: String,
    source: &'a str,
    ticket_type_label: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
    closed_at: Option<IsoDate>,
    last_staff_message_at: Option<IsoDate>,
    last_member_message_at: Option<IsoDate>,
}

#[derive(Serialize)]
struct Tickets<'a> {
    tickets: Vec<ListedTicket<'a>>,
}

/// `GET /api/user/me/tickets`: the latest touched first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let tickets = search!(ticket::Entity => UserId eq session.user_id.as_str(), desc UpdatedAt)
        .limit(LISTED)
        .all(&engine.db)
        .await?;
    // A server Discord doesn't tell is named by its identifier.
    let present = if tickets.is_empty() {
        None
    } else {
        guilds::of_bot().await.ok()
    };
    let servers: HashMap<&str, &guilds::Guild> = present
        .iter()
        .flat_map(|present| present.iter())
        .map(|server| (server.id.as_str(), server))
        .collect();
    let tickets = tickets
        .iter()
        .map(|ticket| {
            let server = servers.get(ticket.guild_id.as_str());
            ListedTicket {
                id: &ticket.id,
                guild_id: &ticket.guild_id,
                guild_name: server.map_or(ticket.guild_id.as_str(), |server| &server.name),
                guild_icon_url: server.and_then(|server| {
                    let hash = server.icon.as_deref()?;
                    Some(identities::still_server_icon(&server.id, hash, ICON, "png"))
                }),
                reason: &ticket.reason,
                description: &ticket.description,
                status: ticket.status.to_value(),
                source: &ticket.source,
                ticket_type_label: ticket.ticket_type_label.as_deref(),
                created_at: IsoDate(ticket.created_at),
                updated_at: IsoDate(ticket.updated_at),
                closed_at: ticket.closed_at.map(IsoDate),
                last_staff_message_at: ticket.last_staff_message_at.map(IsoDate),
                last_member_message_at: ticket.last_member_message_at.map(IsoDate),
            }
        })
        .collect();
    Ok(Json(Tickets { tickets }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownMessage {
    id: String,
    author_name: String,
    is_staff: bool,
    source: String,
    content: String,
    created_at: IsoDate,
}

impl From<written::Model> for ShownMessage {
    fn from(message: written::Model) -> Self {
        Self {
            id: message.id,
            author_name: message.author_name,
            is_staff: message.is_staff,
            source: message.source,
            content: message.content,
            created_at: IsoDate(message.created_at),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenedTicket<'a> {
    id: &'a str,
    guild_id: &'a str,
    guild_name: &'a str,
    reason: &'a str,
    description: &'a str,
    status: String,
    source: &'a str,
    created_at: IsoDate,
    closed_at: Option<IsoDate>,
    messages: Vec<ShownMessage>,
}

/// `GET /api/user/me/tickets/{ticket_id}`: what was written on the site by both, and
/// what the member wrote in the channel.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = session.user_id.as_str();
    let ticket = own_ticket(db, user_id, &ticket_id).await?;
    let (written, posted, server) = tokio::join!(
        search!(written::Entity => TicketId eq ticket.id.as_str(), asc CreatedAt).all(db),
        said_in_channel(&ticket, user_id),
        identities::of_server(&ticket.guild_id, ICON),
    );
    let mut messages = posted;
    messages.extend(written?.into_iter().map(ShownMessage::from));
    messages.sort_by_key(|message| message.created_at.0);
    let ticket = OpenedTicket {
        id: &ticket.id,
        guild_id: &ticket.guild_id,
        guild_name: server
            .as_ref()
            .map_or(ticket.guild_id.as_str(), |(name, _)| name),
        reason: &ticket.reason,
        description: &ticket.description,
        status: ticket.status.to_value(),
        source: &ticket.source,
        created_at: IsoDate(ticket.created_at),
        closed_at: ticket.closed_at.map(IsoDate),
        messages,
    };
    Ok(Json(json!({ "ticket": ticket })).into_response())
}

/// The ticket, `404` for someone else's as for one that doesn't exist.
async fn own_ticket(db: &ADb, user_id: &str, ticket_id: &str) -> Result<ticket::Model, Failure> {
    let ticket = if is_row_id(ticket_id) {
        search!(ticket::Entity => Id eq ticket_id, UserId eq user_id)
            .first(db)
            .await?
    } else {
        None
    };
    ticket.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.ticket_not_found")))
}

/// Where the ticket is on Discord.
fn channel_of(ticket: &ticket::Model) -> Option<&str> {
    ticket.channel_id.as_deref().or(ticket.thread_id.as_deref())
}

/// What the member wrote in the channel of the ticket; nothing once it is gone.
async fn said_in_channel(ticket: &ticket::Model, user_id: &str) -> Vec<ShownMessage> {
    let Some(channel_id) = channel_of(ticket) else {
        return Vec::new();
    };
    let Ok(posted) = messages::history(channel_id, READ_ON_DISCORD, Page::Latest).await else {
        return Vec::new();
    };
    let member = server::member(&ticket.guild_id, user_id).await.ok();
    let shown_name = member
        .as_deref()
        .and_then(Option::as_ref)
        .map(|member| member.shown_name());
    posted
        .into_iter()
        .filter(|message| message.author.id == user_id && !message.content.trim().is_empty())
        .filter_map(|message| {
            let author = message.author;
            let own_name = || author.global_name.unwrap_or(author.username);
            Some(ShownMessage {
                created_at: IsoDate(date_in(&message.timestamp)?),
                id: message.id,
                author_name: shown_name.map_or_else(own_name, str::to_string),
                is_staff: false,
                source: FROM_DISCORD.to_string(),
                content: message.content,
            })
        })
        .collect()
}

/// `POST /api/user/me/tickets/{ticket_id}/reply`: `{ content }`, kept with the ticket and
/// posted in its channel, where it notifies nobody.
pub async fn reply(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = session.user_id.as_str();
    let ticket = own_ticket(db, user_id, &ticket_id).await?;
    let content = sent["content"].as_str().unwrap_or_default().trim();
    let content = cut_text(content, LONGEST_REPLY);
    if content.is_empty() {
        let why = t("api.broadcast_needs_message");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let author = Some(session.username.as_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(UNNAMED);

    let transaction = db.begin().await?;
    let message = written::ActiveModel {
        ticket_id: Set(ticket.id.clone()),
        author_id: Set(Some(user_id.to_string())),
        author_name: Set(author.to_string()),
        is_staff: Set(false),
        source: Set(FROM_SITE.to_string()),
        content: Set(content.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    ticket::Entity::update_many()
        .col_expr(ticket::Column::LastMemberMessageAt, Expr::value(now()))
        .col_expr(ticket::Column::UpdatedAt, Expr::value(now()))
        .filter(ticket::Column::Id.eq(ticket.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    if let Some(channel_id) = channel_of(&ticket) {
        let told = format!("💬 **[{author} via /me]** {content}");
        let told = Message::text(cut_text(&told, LONGEST_MESSAGE));
        // It is kept with the ticket: a channel already gone loses nothing.
        if let Err(error) = messages::post(channel_id, &told).await {
            tracing::warn!(%error, ticket_id, "réponse d'un membre non postée dans son ticket");
        }
    }
    let answer = json!({ "ok": true, "message": ShownMessage::from(message) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
