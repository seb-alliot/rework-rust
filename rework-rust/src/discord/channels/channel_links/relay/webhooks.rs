//! The webhooks the copies are written through.
use runique::prelude::*;

use base_discord::{
    DiscordError,
    requests::webhooks::{self, WebhookKey},
};
use base_memory::short_memory::ShortMemory;

const NAME: &str = "Kotbo Link Relay";
const REASON: &str = "Cross-server channel link relay";

/// By channel.
static KEYS: LazyLock<ShortMemory<WebhookKey>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(3600)));
/// The channels where none could be made: the bot signs there meanwhile.
static REFUSED: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(600)));

/// The one the bot has in the channel, made when there is none; `None` when Discord
/// refuses.
pub async fn key_in(channel_id: &str) -> Option<Arc<WebhookKey>> {
    if let Some(known) = KEYS.recall(channel_id) {
        return Some(known);
    }
    if REFUSED.recall(channel_id).is_some() {
        return None;
    }
    match webhooks::own(channel_id, NAME, REASON).await {
        Ok(webhook) => webhook.key().map(|key| KEYS.keep(channel_id, key)),
        Err(error) => {
            tracing::warn!(%error, channel_id, "pas de webhook pour un pont, le bot signe");
            REFUSED.keep(channel_id, ());
            None
        }
    }
}

/// The one a copy was written through: another may have replaced it since.
pub async fn key_of(
    channel_id: &str,
    webhook_id: &str,
) -> Result<Option<Arc<WebhookKey>>, DiscordError> {
    if let Some(known) = KEYS.recall(channel_id)
        && known.id() == webhook_id
    {
        return Ok(Some(known));
    }
    let all = webhooks::of_channel(channel_id).await?;
    let found = all.into_iter().find(|webhook| webhook.id == webhook_id);
    Ok(found.and_then(|webhook| webhook.key()).map(Arc::new))
}

/// For one somebody removed.
pub fn forget(channel_id: &str) {
    KEYS.forget(channel_id);
}
