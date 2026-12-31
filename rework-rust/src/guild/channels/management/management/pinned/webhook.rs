//! The webhook a pinned message goes through, to show under the name the staff chose.
use runique::{aliases::ADb, prelude::*};

use base_discord::{
    requests::webhooks::{self, WebhookKey},
    rights::permissions::MANAGE_WEBHOOKS,
    server_content::server::{Member, Server},
};
use base_security::secret_box;
use base_web::response::Failure;
use entities_channels::sticky_message::{ActiveModel, Model};
use guild_core::language;

const WEBHOOK: &str = "Kotbo · sticky";

/// The webhook the message goes through, made again when it is gone. `None` when the
/// bot can't make one: it then posts the message itself.
pub(super) async fn own_webhook(
    db: &ADb,
    server: &Server,
    bot: &Member,
    sticky: &mut Model,
) -> Result<Option<WebhookKey>, Failure> {
    let channel_id = &sticky.channel_id;
    if !server.allows(channel_id, bot, MANAGE_WEBHOOKS) {
        return Ok(None);
    }
    if let Some(kept) = kept_webhook(sticky)
        && let Ok(there) = webhooks::of_channel(channel_id).await
        && there.iter().any(|webhook| webhook.id == kept.id())
    {
        return Ok(Some(kept));
    }

    let lang = language::spoken_on(db, server.id()).await;
    let reason = lang.get("bot.y4_sticky_webhook_create_reason");
    let made = match webhooks::create(channel_id, WEBHOOK, &reason).await {
        Ok(made) => made.key(),
        Err(error) => {
            tracing::warn!(%error, channel_id, "webhook du message épinglé non créé");
            None
        }
    };
    let Some(key) = made else {
        return Ok(None);
    };
    // A key that can't be sealed isn't kept: the next message makes another webhook.
    let token = secret_box::seal(key.token());
    ActiveModel {
        id: Set(sticky.id.clone()),
        webhook_id: Set(Some(key.id().to_string())),
        webhook_token: Set(token.clone()),
        ..Default::default()
    }
    .update(db)
    .await?;
    sticky.webhook_id = Some(key.id().to_string());
    sticky.webhook_token = token;
    Ok(Some(key))
}

pub(super) fn kept_webhook(sticky: &Model) -> Option<WebhookKey> {
    let token = secret_box::open(sticky.webhook_token.as_deref()?)?;
    WebhookKey::new(sticky.webhook_id.as_deref()?, &token)
}

/// Removes the webhook made for the message: nothing goes through it any more.
pub(super) async fn remove_webhook(db: &ADb, sticky: &Model) {
    let Some(webhook) = kept_webhook(sticky) else {
        return;
    };
    let lang = language::spoken_on(db, &sticky.guild_id).await;
    let reason = lang.get("bot.y4_sticky_webhook_delete_reason");
    if let Err(error) = webhooks::remove(&webhook, &reason).await {
        let channel_id = &sticky.channel_id;
        tracing::warn!(%error, channel_id, "webhook du message épinglé non supprimé");
    }
}
