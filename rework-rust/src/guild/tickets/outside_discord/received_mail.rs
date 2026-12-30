//! The mails that open a ticket or answer one.
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{
    aliases::ADb,
    axum::{body::Bytes, http::HeaderMap},
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    LONGEST_MESSAGE, LONGEST_SUBJECT, USUAL_SUBJECT, pattern, refused, said_by_asker, sent_body,
    waits_for_staff,
    web_form::{LONGEST_EMAIL, LONGEST_NAME, ServerInPath, is_server_id, new_token, too_many},
};
use base_database::db::{now, short_id};
use base_security::signed_links::is_same;
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use entities_support::{
    ticket::{self, TicketStatus},
    ticket_web_message as message,
};
use guild_core::network::data_server_of;

const EMAIL: &str = "EMAIL";

static MAILS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(120, 300));

/// The address in `Name <address>`.
static IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"<([^>]+)>"));

/// The ticket a mail answers, as the subject of the staff's mails names it.
static TICKET_IN_SUBJECT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\[#([a-z0-9]{10,32})\]"));

/// Refuses a server that takes no mail, and who hasn't its secret.
async fn check_relay(db: &ADb, guild_id: &str, given: &[u8]) -> Result<(), Failure> {
    let server: Option<(bool, Option<String>)> = guild::Entity::find_by_id(guild_id)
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
    // Without a secret set, nobody gets in.
    let is_relay = secret
        .filter(|secret| !secret.is_empty())
        .is_some_and(|secret| is_same(secret.as_bytes(), given));
    if is_relay {
        return Ok(());
    }
    Err(refused(
        StatusCode::UNAUTHORIZED,
        "api.ticket_mail_secret_invalid",
    ))
}

/// A mail as the relay sends it, each part cut to what a ticket holds.
struct Mail<'a> {
    email: String,
    name: String,
    subject: &'a str,
    content: &'a str,
}

impl<'a> Mail<'a> {
    /// Refuses a mail without a sender or without a text.
    fn read(body: &'a Value) -> Result<Self, Failure> {
        let written = |key: &str| body.get(key).and_then(Value::as_str);
        let from = written("from").unwrap_or_default().trim();
        let in_brackets = IN_BRACKETS.captures(from).and_then(|found| found.get(1));
        let email = in_brackets.map_or(from, |email| email.as_str());
        let email = cut_text(&email.to_lowercase(), LONGEST_EMAIL).to_string();
        let around_brackets = IN_BRACKETS.replace(from, "");
        let name = match (written("fromName"), in_brackets) {
            (Some(name), _) => name,
            (None, Some(_)) => around_brackets.trim(),
            (None, None) => "",
        };
        let name = Some(cut_text(name, LONGEST_NAME)).filter(|name| !name.is_empty());
        let name = name.unwrap_or(&email).to_string();
        let subject = written("subject").unwrap_or(USUAL_SUBJECT).trim();
        let content = written("text")
            .or_else(|| written("bodyPlain"))
            .unwrap_or_default()
            .trim();
        let content = cut_text(content, LONGEST_MESSAGE);
        if email.is_empty() || content.is_empty() {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.ticket_mail_incomplete",
            ));
        }
        Ok(Self {
            email,
            name,
            subject: cut_text(subject, LONGEST_SUBJECT),
            content,
        })
    }

    /// The mail as a message of the ticket.
    fn said_in(&self, ticket_id: &str) -> message::ActiveModel {
        said_by_asker(
            ticket_id,
            &self.name,
            Some(&self.email),
            EMAIL,
            self.content,
        )
    }
}

/// The ticket a mail answers: the one its subject names, else the last open one of the
/// sender.
async fn ticket_answered(
    db: &ADb,
    data_id: &str,
    mail: &Mail<'_>,
) -> Result<Option<(String, TicketStatus)>, DbErr> {
    let of_server = Condition::all().add(ticket::Column::GuildId.eq(data_id));
    let named = TICKET_IN_SUBJECT
        .captures(mail.subject)
        .and_then(|found| found.get(1));
    let answered = match named {
        Some(id) => ticket::Entity::find_by_id(id.as_str()).filter(of_server),
        None => ticket::Entity::find()
            .filter(of_server)
            .filter(ticket::Column::RequesterEmail.eq(mail.email.as_str()))
            .filter(ticket::Column::Status.is_in([TicketStatus::Open, TicketStatus::Archived]))
            .order_by_desc(ticket::Column::CreatedAt),
    };
    answered
        .select_only()
        .columns([ticket::Column::Id, ticket::Column::Status])
        .into_tuple()
        .one(db)
        .await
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
    let given = headers
        .get("x-inbound-secret")
        .map(|secret| secret.as_bytes())
        .or_else(|| asked.get("secret").map(String::as_bytes))
        .unwrap_or_default();
    check_relay(db, &guild_id, given).await?;
    let body = sent_body(&body);
    let mail = Mail::read(&body)?;

    let data_id = data_server_of(db, &guild_id, ticket::Entity).await;
    if let Some((answered, status)) = ticket_answered(db, &data_id, &mail).await? {
        let transaction = db.begin().await?;
        mail.said_in(&answered).insert(&transaction).await?;
        waits_for_staff(&transaction, &answered, status).await?;
        transaction.commit().await?;
        tracing::info!(ticket = %answered, %guild_id, "réponse par e-mail ajoutée au ticket");
        let answer = json!({ "ok": true, "ticketId": answered, "appended": true });
        return Ok(Json(answer).into_response());
    }

    let token = new_token()?;
    let transaction = db.begin().await?;
    let created = ticket::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        mode: Set(EMAIL.to_string()),
        source: Set(EMAIL.to_string()),
        user_id: Set(format!("email:{}", mail.email)),
        username: Set(mail.name.clone()),
        requester_email: Set(Some(mail.email.clone())),
        web_access_token: Set(Some(token.clone())),
        reason: Set(mail.subject.to_string()),
        description: Set(mail.content.to_string()),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    mail.said_in(&created.id).insert(&transaction).await?;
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
