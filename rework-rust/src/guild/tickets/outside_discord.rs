//! `/api/public/tickets`: the support asked without Discord. A visitor opens
//! a ticket from the server's web form and answers through the link they were
//! given; a mail relay hands over the messages sent to the server's address.
//! The staff reads and answers them from the dashboard.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Bytes, http::HeaderMap},
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{Condition, TransactionTrait};

use crate::{
    common::{
        crypto::{hex, random_bytes},
        db::now,
        format::{iso_date, strings_in},
        limits::rate_limiter,
        request::VisitorIp,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::{
        guild,
        ticket::{self, TicketStatus},
        ticket_web_message as message,
    },
    guild::network::data_server,
};

const WEB: &str = "WEB";
const EMAIL: &str = "EMAIL";
/// The subject kept for a mail that has none.
const USUAL_SUBJECT: &str = "Demande par e-mail";
/// Written in the ticket under what the visitor says their account is.
const DECLARED_ACCOUNT: &str = "ID Discord déclaré (non vérifié) : ";

const LONGEST_NAME: usize = 80;
const LONGEST_EMAIL: usize = 160;
const LONGEST_SUBJECT: usize = 200;
const LONGEST_MESSAGE: usize = 4000;

/// Without signing in, a limit by address keeps the database from filling up.
static OPENINGS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 600));
static ANSWERS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 600));
static MAILS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(120, 300));

static EMAIL_SHAPE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\s@]+@[^\s@]+\.[^\s@]+$"));
/// The address in `Name <address>`.
static IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"<([^>]+)>"));
/// The ticket a mail answers, as the subject of the staff's mails names it.
static TICKET_IN_SUBJECT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\[#([a-z0-9]{10,32})\]"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the tickets are valid")
}

#[derive(Deserialize)]
pub struct ServerInPath {
    guild_id: String,
}

#[derive(Deserialize)]
pub struct TokenInPath {
    token: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// The bot's limit answers in plain text.
fn too_many() -> Response {
    let why = t("api.too_many_requests_later");
    (StatusCode::TOO_MANY_REQUESTS, why).into_response()
}

/// 17 to 20 digits: narrower than elsewhere, as the bot checks here.
fn is_server_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// What was sent, `null` for what isn't JSON.
fn sent(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or_default()
}

/// `tkt_` and 36 random hexadecimal digits: what the visitor follows their
/// ticket with.
fn new_token() -> Result<String, Failure> {
    let Some(bytes) = random_bytes::<18>() else {
        return Err(refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.internal_error",
        ));
    };
    Ok(format!("tkt_{}", hex(&bytes)))
}

/// The type asked for, unless it is kept for some roles: nobody knows which
/// roles a visitor has.
fn open_type<'a>(types: Option<&'a Value>, asked: &str) -> Option<&'a Value> {
    let named = types?
        .as_array()?
        .iter()
        .find(|kind| kind.get("id").and_then(Value::as_str) == Some(asked))?;
    let is_kept = named
        .get("openerRoleIds")
        .is_some_and(|roles| strings_in(roles).any(|role| !role.trim().is_empty()));
    (!is_kept).then_some(named)
}

/// A message of the one who asked, written to the ticket.
fn said_by_asker(
    ticket_id: &str,
    name: &str,
    email: Option<&str>,
    source: &str,
    content: &str,
) -> message::ActiveModel {
    message::ActiveModel {
        ticket_id: Set(ticket_id.to_string()),
        author_name: Set(name.to_string()),
        author_email: Set(email.map(String::from)),
        is_staff: Set(false),
        source: Set(source.to_string()),
        content: Set(content.to_string()),
        ..Default::default()
    }
}

/// The asker spoke last: the ticket waits for the staff, and opens again if it
/// was closed.
async fn waits_for_staff(db: &ADb, ticket: &ticket::Model) -> Result<(), DbErr> {
    let mut changes = ticket::ActiveModel {
        id: Set(ticket.id.clone()),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    };
    if ticket.status == TicketStatus::Closed {
        changes.status = Set(TicketStatus::Open);
        changes.closed_at = Set(None);
    }
    changes.update(db).await?;
    Ok(())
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

    let body = sent(&body);
    let name = cut(text(body.get("name")), LONGEST_NAME);
    let email = cut(text(body.get("email")), LONGEST_EMAIL);
    let subject = cut(text(body.get("subject")), LONGEST_SUBJECT);
    let description = cut(text(body.get("description")), LONGEST_MESSAGE);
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
    let data_id = data_server(db, &guild_id).await;
    let transaction = db.begin().await?;
    let created = ticket::ActiveModel {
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
    let body = sent(&body);
    let content = cut(text(body.get("content")), LONGEST_MESSAGE);
    if content.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.ticket_message_empty"));
    }
    let db = &engine.db;
    let Some(ticket) = ticket::Entity::find()
        .filter(ticket::Column::WebAccessToken.eq(token))
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.ticket_not_found"));
    };

    let mut said = said_by_asker(
        &ticket.id,
        &ticket.username,
        ticket.requester_email.as_deref(),
        WEB,
        content,
    );
    // A ticket opened from the web has no Discord account behind it.
    if !ticket.user_id.starts_with("web:") {
        said.author_id = Set(Some(ticket.user_id.clone()));
    }
    let said = said.insert(db).await?;
    waits_for_staff(db, &ticket).await?;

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

/// Compares every byte: the time taken tells nothing of the secret.
fn is_same(expected: &[u8], sent: &[u8]) -> bool {
    expected.len() == sent.len()
        && expected
            .iter()
            .zip(sent)
            .fold(0, |differences, (one, other)| differences | (one ^ other))
            == 0
}

/// `POST /api/public/tickets/{guild_id}/inbound-email`: a mail handed over by
/// the server's relay, which proves itself with the server's secret. It joins
/// the ticket it answers, or the sender's last open one; otherwise it opens one.
pub async fn receive_mail(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    Query(asked): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    if !MAILS.is_allowed(&visitor.key()) {
        return Ok(too_many());
    }
    if !is_server_id(&guild_id) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.ticket_server_invalid",
        ));
    }
    let db = &engine.db;
    let server: Option<(bool, Option<String>)> = guild::Entity::find_by_id(guild_id.as_str())
        .select_only()
        .columns([
            guild::Column::TicketInboundEmailEnabled,
            guild::Column::TicketInboundEmailSecret,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, secret)) = server else {
        return Err(refused(StatusCode::FORBIDDEN, "api.ticket_mail_off"));
    };
    let given = headers
        .get("x-inbound-secret")
        .map(|secret| secret.as_bytes())
        .or_else(|| asked.get("secret").map(String::as_bytes))
        .unwrap_or_default();
    // Without a secret set, nobody gets in.
    let is_relay = secret
        .filter(|secret| !secret.is_empty())
        .is_some_and(|secret| is_same(secret.as_bytes(), given));
    if !is_relay {
        return Err(refused(
            StatusCode::UNAUTHORIZED,
            "api.ticket_mail_secret_invalid",
        ));
    }

    let body = sent(&body);
    let written = |key: &str| body.get(key).and_then(Value::as_str);
    let from = written("from").unwrap_or_default().trim();
    let in_brackets = IN_BRACKETS.captures(from).and_then(|found| found.get(1));
    let from_email = in_brackets
        .map_or(from, |email| email.as_str())
        .to_lowercase();
    let from_email = cut(&from_email, LONGEST_EMAIL);
    let around_brackets = IN_BRACKETS.replace(from, "");
    let from_name = match (written("fromName"), in_brackets) {
        (Some(name), _) => name,
        (None, Some(_)) => around_brackets.trim(),
        (None, None) => "",
    };
    let from_name = Some(cut(from_name, LONGEST_NAME))
        .filter(|name| !name.is_empty())
        .unwrap_or(from_email);
    let subject = cut(
        written("subject").unwrap_or(USUAL_SUBJECT).trim(),
        LONGEST_SUBJECT,
    );
    let content = written("text")
        .or_else(|| written("bodyPlain"))
        .unwrap_or_default()
        .trim();
    let content = cut(content, LONGEST_MESSAGE);
    if from_email.is_empty() || content.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.ticket_mail_incomplete",
        ));
    }

    let data_id = data_server(db, &guild_id).await;
    let of_server = Condition::all().add(ticket::Column::GuildId.eq(data_id.as_str()));
    let named = TICKET_IN_SUBJECT
        .captures(subject)
        .and_then(|found| found.get(1));
    let answered = match named {
        Some(id) => {
            ticket::Entity::find_by_id(id.as_str())
                .filter(of_server)
                .one(db)
                .await?
        }
        None => {
            ticket::Entity::find()
                .filter(of_server)
                .filter(ticket::Column::RequesterEmail.eq(from_email))
                .filter(ticket::Column::Status.is_in([TicketStatus::Open, TicketStatus::Archived]))
                .order_by_desc(ticket::Column::CreatedAt)
                .one(db)
                .await?
        }
    };
    if let Some(answered) = answered {
        said_by_asker(&answered.id, from_name, Some(from_email), EMAIL, content)
            .insert(db)
            .await?;
        waits_for_staff(db, &answered).await?;
        tracing::info!(ticket = %answered.id, %guild_id, "réponse par e-mail ajoutée au ticket");
        let answer = json!({ "ok": true, "ticketId": answered.id, "appended": true });
        return Ok(Json(answer).into_response());
    }

    let token = new_token()?;
    let transaction = db.begin().await?;
    let created = ticket::ActiveModel {
        guild_id: Set(data_id),
        mode: Set(EMAIL.to_string()),
        source: Set(EMAIL.to_string()),
        user_id: Set(format!("email:{from_email}")),
        username: Set(from_name.to_string()),
        requester_email: Set(Some(from_email.to_string())),
        web_access_token: Set(Some(token.clone())),
        reason: Set(subject.to_string()),
        description: Set(content.to_string()),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    said_by_asker(&created.id, from_name, Some(from_email), EMAIL, content)
        .insert(&transaction)
        .await?;
    transaction.commit().await?;
    tracing::info!(ticket = %created.id, %guild_id, "ticket ouvert par e-mail");
    let answer = json!({
        "ok": true,
        "ticketId": created.id,
        "trackingToken": token,
        "appended": false,
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
