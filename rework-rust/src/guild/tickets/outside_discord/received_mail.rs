//! The mails that open a ticket or answer one.
use runique::{
    axum::{body::Bytes, http::HeaderMap},
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use sea_orm::{Condition, TransactionTrait};

use super::{
    LONGEST_MESSAGE, LONGEST_SUBJECT, USUAL_SUBJECT, pattern, refused, said_by_asker, sent_body,
    waits_for_staff,
    web_form::{LONGEST_EMAIL, LONGEST_NAME, ServerInPath, is_server_id, new_token, too_many},
};
use base::common::security::signed_links::is_same;
use base::common::{
    database::db::now,
    web::{limits::rate_limiter, request::VisitorIp, response::Failure, sent_values::cut_text},
};
use entities_servers::guild;
use entities_support::ticket::{self, TicketStatus};
use guild_core::network::data_server;

const EMAIL: &str = "EMAIL";

static MAILS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(120, 300));

/// The address in `Name <address>`.
static IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"<([^>]+)>"));

/// The ticket a mail answers, as the subject of the staff's mails names it.
static TICKET_IN_SUBJECT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\[#([a-z0-9]{10,32})\]"));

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

    let body = sent_body(&body);
    let written = |key: &str| body.get(key).and_then(Value::as_str);
    let from = written("from").unwrap_or_default().trim();
    let in_brackets = IN_BRACKETS.captures(from).and_then(|found| found.get(1));
    let from_email = in_brackets
        .map_or(from, |email| email.as_str())
        .to_lowercase();
    let from_email = cut_text(&from_email, LONGEST_EMAIL);
    let around_brackets = IN_BRACKETS.replace(from, "");
    let from_name = match (written("fromName"), in_brackets) {
        (Some(name), _) => name,
        (None, Some(_)) => around_brackets.trim(),
        (None, None) => "",
    };
    let from_name = Some(cut_text(from_name, LONGEST_NAME))
        .filter(|name| !name.is_empty())
        .unwrap_or(from_email);
    let subject = cut_text(
        written("subject").unwrap_or(USUAL_SUBJECT).trim(),
        LONGEST_SUBJECT,
    );
    let content = written("text")
        .or_else(|| written("bodyPlain"))
        .unwrap_or_default()
        .trim();
    let content = cut_text(content, LONGEST_MESSAGE);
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
