//! The form of the website, and the answers of the visitor.
use runique::sea_orm::TransactionTrait;
use runique::{
    axum::body::Bytes,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    DECLARED_ACCOUNT, LONGEST_MESSAGE, LONGEST_SUBJECT, pattern, refused, said_by_asker, sent_body,
    waits_for_staff,
};
use base_database::db::{now, short_id};
use base_security::crypto::{hex, random_bytes};
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::{
    format::{iso_date, strings_in},
    sent_values::{cut_text, text},
};
use entities_servers::guild;
use entities_support::ticket::{self, TicketStatus};
use guild_core::network::data_server_of;

const WEB: &str = "WEB";

pub(super) const LONGEST_NAME: usize = 80;

pub(super) const LONGEST_EMAIL: usize = 160;

/// Without signing in, a limit by address keeps the database from filling up.
static OPENINGS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 600));

static ANSWERS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 600));

static EMAIL_SHAPE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\s@]+@[^\s@]+\.[^\s@]+$"));

#[derive(Deserialize)]
pub struct ServerInPath {
    pub(super) guild_id: String,
}

#[derive(Deserialize)]
pub struct TokenInPath {
    pub(super) token: String,
}

/// The bot's limit answers in plain text.
pub(super) fn too_many() -> Response {
    let why = t("api.too_many_requests_later");
    (StatusCode::TOO_MANY_REQUESTS, why).into_response()
}

/// 17 to 20 digits: narrower than elsewhere, as the bot checks here.
pub(super) fn is_server_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// `tkt_` and 36 random hexadecimal digits: what the visitor follows their
/// ticket with.
pub(super) fn new_token() -> Result<String, Failure> {
    let Some(bytes) = random_bytes::<18>() else {
        return Err(refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.internal_error",
        ));
    };
    Ok(format!("tkt_{}", hex(&bytes)))
}

/// The type asked for, unless the web form leaves it out or it is kept for some roles:
/// nobody knows which roles a visitor has.
fn open_type<'a>(types: Option<&'a Value>, asked: &str) -> Option<&'a Value> {
    let named = types?
        .as_array()?
        .iter()
        .find(|kind| kind.get("id").and_then(Value::as_str) == Some(asked))?;
    is_open_on_web(named).then_some(named)
}

/// Whether the web form offers the type `kind`.
pub(super) fn is_open_on_web(kind: &Value) -> bool {
    let is_kept = kind
        .get("openerRoleIds")
        .is_some_and(|roles| strings_in(roles).any(|role| !role.trim().is_empty()));
    kind.get("webEnabled") != Some(&Value::Bool(false)) && !is_kept
}

/// `POST /api/public/tickets/{guild_id}`: a ticket from the web form.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    body: Bytes,
) -> Result<Response, Failure> {
    if !OPENINGS.is_allowed(&visitor.key()) {
        return Ok(too_many());
    }
    if !is_server_id(&guild_id) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.ticket_server_invalid",
        ));
    }
    let db = &engine.db;
    let server: Option<(bool, Option<Value>)> = guild::Entity::find_by_id(guild_id.as_str())
        .select_only()
        .columns([
            guild::Column::TicketWebFormEnabled,
            guild::Column::TicketTypes,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, types)) = server else {
        return Err(refused(StatusCode::FORBIDDEN, "api.ticket_web_form_off"));
    };

    let body = sent_body(&body);
    let name = cut_text(text(body.get("name")), LONGEST_NAME);
    let email = cut_text(text(body.get("email")), LONGEST_EMAIL);
    let subject = cut_text(text(body.get("subject")), LONGEST_SUBJECT);
    let description = cut_text(text(body.get("description")), LONGEST_MESSAGE);
    let account = Some(text(body.get("discordId"))).filter(|id| is_server_id(id));
    if name.is_empty() || subject.is_empty() || description.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.ticket_fields_required",
        ));
    }
    if !email.is_empty() && !EMAIL_SHAPE.is_match(email) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.ticket_email_invalid"));
    }
    let asked_type = body.get("ticketTypeId").and_then(Value::as_str);
    let kind = asked_type
        .filter(|asked| !asked.is_empty())
        .and_then(|asked| open_type(types.as_ref(), asked));
    let label = kind.and_then(|kind| {
        let named = |key: &str| kind.get(key).filter(|name| !name.is_null());
        named("label").or_else(|| named("name"))?.as_str()
    });

    let token = new_token()?;
    let email = Some(email).filter(|email| !email.is_empty());
    // The account a visitor types isn't checked: it can't name who owns the ticket.
    let asker = match email {
        Some(email) => format!("web:{}", email.to_lowercase()),
        None => format!("web:{}", &token[..14]),
    };
    let told = match account {
        Some(account) => format!("{description}\n\n{DECLARED_ACCOUNT}{account}"),
        None => description.to_string(),
    };
    // The tickets of a server in a network are kept on the one whose data it uses.
    let data_id = data_server_of(db, &guild_id, ticket::Entity).await;
    let transaction = db.begin().await?;
    let created = ticket::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        mode: Set(WEB.to_string()),
        source: Set(WEB.to_string()),
        user_id: Set(asker),
        username: Set(name.to_string()),
        requester_email: Set(email.map(String::from)),
        web_access_token: Set(Some(token.clone())),
        ticket_type_id: Set(asked_type.filter(|_| kind.is_some()).map(String::from)),
        ticket_type_label: Set(label.map(String::from)),
        reason: Set(subject.to_string()),
        description: Set(told),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    said_by_asker(&created.id, name, email, WEB, description)
        .insert(&transaction)
        .await?;
    transaction.commit().await?;

    let answer = json!({ "ok": true, "ticketId": created.id, "trackingToken": token });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `POST /api/public/tickets/track/{token}/reply`: the asker answers through
/// the link of their ticket.
pub async fn answer(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(TokenInPath { token }): Path<TokenInPath>,
    body: Bytes,
) -> Result<Response, Failure> {
    if !ANSWERS.is_allowed(&visitor.key()) {
        return Ok(too_many());
    }
    let body = sent_body(&body);
    let content = cut_text(text(body.get("content")), LONGEST_MESSAGE);
    if content.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.ticket_message_empty"));
    }
    let db = &engine.db;
    let ticket: Option<(String, String, String, Option<String>, TicketStatus)> =
        search!(ticket::Entity => WebAccessToken eq token)
            .into_select()
            .select_only()
            .columns([
                ticket::Column::Id,
                ticket::Column::UserId,
                ticket::Column::Username,
                ticket::Column::RequesterEmail,
                ticket::Column::Status,
            ])
            .into_tuple()
            .one(db)
            .await?;
    let Some((ticket_id, user_id, username, email, status)) = ticket else {
        return Err(refused(StatusCode::NOT_FOUND, "api.ticket_not_found"));
    };

    let mut said = said_by_asker(&ticket_id, &username, email.as_deref(), WEB, content);
    // A ticket opened from the web has no Discord account behind it.
    if !user_id.starts_with("web:") {
        said.author_id = Set(Some(user_id));
    }
    let transaction = db.begin().await?;
    let said = said.insert(&transaction).await?;
    waits_for_staff(&transaction, &ticket_id, status).await?;
    transaction.commit().await?;

    let answer = json!({
        "ok": true,
        "message": {
            "id": said.id,
            "authorName": said.author_name,
            "isStaff": false,
            "source": said.source,
            "content": said.content,
            "createdAt": iso_date(&said.created_at),
        },
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
