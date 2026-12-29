//! `GET /api/public/tickets/{server}/info` and `/api/public/tickets/track/{token}`: the
//! support desk of a server, and a ticket as who follows it reads it.
// Bot: publicTickets.ts.
use runique::{
    prelude::{Serialize, serde_json::Value, *},
    translation::current_lang,
};

use super::{
    pattern, refused,
    web_form::{ServerInPath, TokenInPath, is_open_on_web, is_server_id, too_many},
};
use base_discord_people::identities;
use base_web::{
    custom_domain::is_out_of_reach, limits::rate_limiter, request::VisitorIp, response::Failure,
};
use base_writing::format::IsoDate;
use entities_servers::guild;
use entities_support::{ticket, ticket_web_message as message};

const ICON: u16 = 128;

/// The lengths of the name a server chooses for this address.
const NAME_LENGTHS: std::ops::RangeInclusive<usize> = 3..=40;

/// Shorter than any token given.
const SHORTEST_TOKEN: usize = 12;

const UNNAMED_TYPE: &str = "Support";

/// Following a ticket asks for it again and again.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 5 * 60));

/// The Markdown and the emojis of a title of Discord, shown here as plain text.
static MARKS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<a?:[0-9A-Za-z_]+:\d+>|^#{1,3}\s+|\*|__|~~|`"));

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[a-z0-9]+(?:-[a-z0-9]+)*$"));

/// A desk as its page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Desk {
    pub guild_id: String,
    pub guild_name: String,
    pub icon_url: Option<String>,
    pub enabled: bool,
    pub title: String,
    pub description: String,
    pub ticket_types: Vec<OfferedType>,
}

#[derive(Serialize)]
pub struct OfferedType {
    pub id: String,
    pub name: String,
    pub description: String,
    pub emoji: String,
}

impl OfferedType {
    fn of(kind: &Value) -> Self {
        let written = |key: &str| kind[key].as_str().map(str::to_string);
        Self {
            id: written("id").unwrap_or_default(),
            name: written("label")
                .or_else(|| written("name"))
                .unwrap_or_else(|| UNNAMED_TYPE.to_string()),
            description: written("description").unwrap_or_default(),
            emoji: written("emoji").unwrap_or_default(),
        }
    }
}

/// `GET /api/public/tickets/{guild_id}/info`
pub async fn read_desk(
    Extension(engine): Extension<AEngine>,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
) -> Result<Response, Failure> {
    Ok(Json(desk(&engine, &guild_id).await?).into_response())
}

/// The desk of a server, named by its id or by the name it chose for this address.
pub async fn desk(engine: &AEngine, named: &str) -> Result<Desk, Failure> {
    type Row = (String, bool, Option<Value>, String, String);

    let named = named.to_lowercase();
    let column = if is_server_id(&named) {
        guild::Column::Id
    } else if is_address(&named) {
        guild::Column::TicketWebSlug
    } else {
        let why = "api.ticket_server_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    };
    let server: Option<Row> = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::TicketWebFormEnabled,
            guild::Column::TicketTypes,
            guild::Column::TicketEmbedTitle,
            guild::Column::TicketEmbedDesc,
        ])
        .filter(column.eq(named))
        .into_tuple()
        .one(&engine.db)
        .await?;
    let unknown = || refused(StatusCode::NOT_FOUND, "api.audit_server_not_found");
    let (guild_id, enabled, types, title, description) = server
        .filter(|(guild_id, ..)| !is_out_of_reach(guild_id))
        .ok_or_else(unknown)?;

    let types = types.as_ref().and_then(Value::as_array);
    let types = types.into_iter().flatten();
    let offered = types.filter(|kind| is_open_on_web(kind));
    let title = MARKS.replace_all(&title, "");
    let title = match title.trim() {
        "" => current_lang().get("bot.y3_ticket_open_ticket").into_owned(),
        title => title.to_string(),
    };
    let (guild_name, icon_url) = name_and_icon(&guild_id).await;
    Ok(Desk {
        guild_id,
        guild_name,
        icon_url,
        enabled,
        title,
        description,
        ticket_types: offered.map(OfferedType::of).collect(),
    })
}

fn is_address(named: &str) -> bool {
    let is_number = named.bytes().all(|byte| byte.is_ascii_digit());
    NAME_LENGTHS.contains(&named.len()) && !is_number && ADDRESS.is_match(named)
}

async fn name_and_icon(guild_id: &str) -> (String, Option<String>) {
    let known = identities::of_server(guild_id, ICON).await;
    known.unwrap_or_else(|| {
        let unnamed = current_lang().get("bot.x2_ih_verif_server_fallback");
        (unnamed.into_owned(), None)
    })
}

/// A ticket as who asked for help follows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowedTicket {
    pub id: String,
    pub guild_id: String,
    pub guild_name: String,
    pub username: String,
    pub reason: String,
    pub description: String,
    pub status: &'static str,
    pub source: String,
    pub created_at: IsoDate,
    pub closed_at: Option<IsoDate>,
    pub messages: Vec<FollowedMessage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowedMessage {
    pub id: String,
    pub author_name: String,
    pub is_staff: bool,
    pub source: String,
    pub content: String,
    pub created_at: IsoDate,
}

#[derive(Serialize)]
struct Answer {
    ticket: FollowedTicket,
}

/// `GET /api/public/tickets/track/{token}`
pub async fn read_followed(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(TokenInPath { token }): Path<TokenInPath>,
) -> Result<Response, Failure> {
    if !may_read(&visitor) {
        return Ok(too_many());
    }
    let ticket = followed(&engine, &token).await?;
    Ok(Json(Answer { ticket }).into_response())
}

/// The ticket followed with `token`. The caller limits how often it is asked.
pub async fn followed(engine: &AEngine, token: &str) -> Result<FollowedTicket, Failure> {
    if token.len() < SHORTEST_TOKEN {
        let why = "api.broadcast_media_token_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let db = &engine.db;
    let ticket = search!(ticket::Entity => WebAccessToken eq token)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.ticket_not_found"))?;
    let messages = search!(message::Entity => TicketId eq ticket.id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    let (guild_name, _) = name_and_icon(&ticket.guild_id).await;
    let messages = messages.into_iter().map(|message| FollowedMessage {
        id: message.id,
        author_name: message.author_name,
        is_staff: message.is_staff,
        source: message.source,
        content: message.content,
        created_at: IsoDate(message.created_at),
    });
    Ok(FollowedTicket {
        messages: messages.collect(),
        id: ticket.id,
        guild_id: ticket.guild_id,
        guild_name,
        username: ticket.username,
        reason: ticket.reason,
        description: ticket.description,
        status: ticket.status.db_value(),
        source: ticket.source,
        created_at: IsoDate(ticket.created_at),
        closed_at: ticket.closed_at.map(IsoDate),
    })
}

/// Whether the visitor may read followed tickets once more.
pub fn may_read(visitor: &VisitorIp) -> bool {
    READS.is_allowed(&visitor.key())
}
