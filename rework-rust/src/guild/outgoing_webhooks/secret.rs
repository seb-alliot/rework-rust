//! The secret the events are signed with.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;

use super::{WebhookInPath, check_admin, find, note};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        security::{crypto::random_text, secret_box},
        web::response::Failure,
    },
};
use entities_channels::outgoing_webhook::ActiveModel;
use guild_core::access::InGuild;

/// `GET /outgoing-webhooks/{webhook_id}/secret`
pub async fn read_secret(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let secret = reveal(&engine.db, &member, &webhook_id).await?;
    Ok(Json(json!({ "secret": secret })).into_response())
}

/// The secret of a webhook. The journal keeps who saw it.
pub async fn reveal(db: &ADb, member: &InGuild, id: &str) -> Result<String, Failure> {
    check_admin(member)?;
    let webhook = find(db, &member.guild_id, id).await?;
    let Some(secret) = secret_box::open(&webhook.secret) else {
        return Err(if secret_box::is_available() {
            Failure::refused(StatusCode::CONFLICT, &t("api.webhook_secret_unreadable"))
        } else {
            no_encryption()
        });
    };
    let details = format!("« {} ».", webhook.name);
    note(db, member, "Affichage secret webhook sortant", &details).await;
    Ok(secret)
}

/// `POST /outgoing-webhooks/{webhook_id}/rotate-secret`
pub async fn rotate_secret(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    let (secret, sealed) = new_secret()?;
    let changed = ActiveModel {
        id: Unchanged(webhook.id),
        secret: Set(sealed),
        ..Default::default()
    }
    .update(&engine.db)
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    changed?;
    let details = format!("« {} ».", webhook.name);
    note(
        &engine.db,
        &member,
        "Rotation secret webhook sortant",
        &details,
    )
    .await;
    Ok(Json(json!({ "secret": secret })).into_response())
}

/// A new secret, and the same encrypted for the database.
pub(super) fn new_secret() -> Result<(String, String), Failure> {
    let random = random_text::<24>().ok_or_else(no_encryption)?;
    let secret = format!("whsec_{random}");
    let sealed = secret_box::seal(&secret).ok_or_else(no_encryption)?;
    Ok((secret, sealed))
}

fn no_encryption() -> Failure {
    Failure::refused(
        StatusCode::SERVICE_UNAVAILABLE,
        &t("api.encryption_unavailable"),
    )
}
