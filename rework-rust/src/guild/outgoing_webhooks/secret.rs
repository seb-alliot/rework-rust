//! The secret the events are signed with.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use super::{WebhookInPath, check_admin, find, not_found, note};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_security::{crypto::random_text, secret_box};
use base_web::response::Failure;
use entities_channels::outgoing_webhook::{ActiveModel, Column, Entity};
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
    let (secret, sealed) = match new_secret() {
        Ok(new) => new,
        Err(refusal) => {
            // A webhook that isn't there is said first.
            find(&engine.db, &member.guild_id, &webhook_id).await?;
            return Err(refusal);
        }
    };
    let changed = Entity::update_many()
        .set(ActiveModel {
            secret: Set(sealed),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(webhook_id))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec_with_returning(&engine.db)
        .await;
    if changed.as_ref().is_ok_and(Vec::is_empty) {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    let webhook = changed?.into_iter().next().ok_or_else(not_found)?;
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
