//! Creating a webhook, changing it and removing it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{
    LONGEST_NAME, WebhookInPath, address, events, find, invalid, note, secret::new_secret,
    webhook_as_json, with_last_day,
};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::web::{
        request::JsonBody,
        response::Failure,
        sent_values::{cut_text, text},
    },
};
use entities_channels::outgoing_webhook::{ActiveModel, Column, Entity, Model};
use entities_servers::guild;
use guild_core::access::InGuild;
use reqwest::Url;

pub(super) const MOST_WEBHOOKS: u64 = 10;

/// `POST /outgoing-webhooks`. The answer holds the secret.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let added = add(&engine.db, &member, &body).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let (webhook, secret) = added?;
    let events = webhook.events.as_deref().unwrap_or_default().join(", ");
    let details = format!(
        "« {} » vers {} ({events}).",
        webhook.name,
        host_of(&webhook.url)
    );
    note(&engine.db, &member, "Création webhook sortant", &details).await;
    let answer = json!({ "webhook": with_last_day(&webhook, 0, 0, 0), "secret": secret });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

pub(super) async fn add(
    db: &ADb,
    member: &InGuild,
    body: &Value,
) -> Result<(Model, String), Failure> {
    let name = name_in(body)?;
    let events = events_in(body)?;
    let url = url_in(body)?;
    let guild_id = member.guild_id.as_str();
    let (secret, sealed) = new_secret()?;

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit.
    guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let count = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .count(&transaction)
        .await?;
    if count >= MOST_WEBHOOKS {
        let why = tf("api.webhook_limit", &[MOST_WEBHOOKS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let webhook = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(name),
        url: Set(url),
        events: Set(Some(events)),
        secret: Set(sealed),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok((webhook, secret))
}

/// `PATCH /outgoing-webhooks/{webhook_id}`: changes the fields sent.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let changed = change_sent(&engine.db, &member.guild_id, &webhook_id, &body).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let (webhook, fields) = changed?;
    let fields = if fields.is_empty() {
        "aucun changement".to_string()
    } else {
        fields.join(", ")
    };
    let details = format!("« {} » : {fields}.", webhook.name);
    note(
        &engine.db,
        &member,
        "Modification webhook sortant",
        &details,
    )
    .await;
    Ok(Json(json!({ "webhook": webhook_as_json(&webhook) })).into_response())
}

/// Gives the webhook as it is now, with the names of the fields changed.
async fn change_sent(
    db: &ADb,
    guild_id: &str,
    id: &str,
    body: &Value,
) -> Result<(Model, Vec<&'static str>), Failure> {
    let saved = find(db, guild_id, id).await?;
    let mut changes = ActiveModel {
        id: Unchanged(saved.id.clone()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    if body.get("name").is_some() {
        changes.name = Set(name_in(body)?);
        fields.push("name");
    }
    if body.get("url").is_some() {
        changes.url = Set(url_in(body)?);
        fields.push("url");
    }
    if body.get("events").is_some() {
        changes.events = Set(Some(events_in(body)?));
        fields.push("events");
    }
    if let Some(enabled) = body.get("enabled").and_then(Value::as_bool) {
        changes.enabled = Set(enabled);
        fields.push("enabled");
        if enabled {
            // Its next failure would turn it off again at once.
            changes.consecutive_failures = Set(0);
            changes.disabled_reason = Set(None);
        }
    }
    if fields.is_empty() {
        return Ok((saved, fields));
    }
    Ok((changes.update(db).await?, fields))
}

/// `DELETE /outgoing-webhooks/{webhook_id}`, with the log of its deliveries.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(webhook.id.as_str()))
        .exec(&engine.db)
        .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    removed?;
    let details = format!("« {} » vers {}.", webhook.name, host_of(&webhook.url));
    note(&engine.db, &member, "Suppression webhook sortant", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

fn name_in(body: &Value) -> Result<String, Failure> {
    let name = cut_text(text(body.get("name")), LONGEST_NAME);
    if name.is_empty() {
        return Err(invalid("api.webhook_name_missing"));
    }
    Ok(name.to_string())
}

fn events_in(body: &Value) -> Result<Vec<String>, Failure> {
    let events = events::chosen(body.get("events"));
    if events.is_empty() {
        return Err(invalid("api.webhook_events_missing"));
    }
    Ok(events)
}

fn url_in(body: &Value) -> Result<String, Failure> {
    address::checked(text(body.get("url")))
        .map(String::from)
        .map_err(invalid)
}

fn host_of(url: &str) -> String {
    let url = Url::parse(url).ok();
    let host = url.as_ref().and_then(Url::host_str);
    host.unwrap_or("?").to_string()
}
