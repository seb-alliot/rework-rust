//! The webhook the messages of the threads are sent through, under the name of a persona.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock, tracing};

use base_discord::requests::webhooks::{self, WebhookKey};

const NAME: &str = "Kotbo Accueil";
const REASON: &str = "Webhook du système d'accueil personnalisé";

/// By channel: Discord isn't asked at each arrival.
static KNOWN: LazyLock<Mutex<HashMap<String, WebhookKey>>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, HashMap<String, WebhookKey>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The webhook of the channel, made when there is none; `None` when the bot can't.
pub async fn of_channel(channel_id: &str) -> Option<WebhookKey> {
    let kept = known().get(channel_id).cloned();
    if kept.is_some() {
        return kept;
    }
    match webhooks::own(channel_id, NAME, REASON).await {
        Ok(webhook) => {
            let key = webhook.key()?;
            known().insert(channel_id.to_string(), key.clone());
            Some(key)
        }
        Err(error) => {
            tracing::warn!(%error, channel_id, "webhook d'accueil impossible à créer");
            None
        }
    }
}

/// It failed: the next thread looks for it again.
pub fn forget(channel_id: &str) {
    known().remove(channel_id);
}
