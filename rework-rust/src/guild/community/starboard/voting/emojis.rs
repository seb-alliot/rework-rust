//! The emojis of the votes, as the settings keep them: a plain one, or the identifier of
//! one of the server's own.
use std::sync::LazyLock;

use runique::prelude::{Duration, tracing};

use crate::configuration::kept_settings::KeptSettings;
use base_discord::{
    requests::{
        messages,
        recent::{Recent, STALE_TTL},
    },
    server_content::expressions::{self, Emoji},
};
use guild_reputation::formulaires::emoji_key;

/// Shown when the server lost its emoji, or chose none.
const USUAL: &str = "⭐";

static OF_SERVERS: LazyLock<Recent<Vec<Emoji>>> =
    LazyLock::new(|| Recent::new(Duration::from_secs(60), STALE_TTL));

/// The emoji as a message writes it; `None` for one the server doesn't have.
async fn written(guild_id: &str, saved: &str) -> Option<String> {
    let key = emoji_key(saved);
    let is_own = (15..=25).contains(&key.len()) && key.bytes().all(|byte| byte.is_ascii_digit());
    if !is_own {
        return Some(key.to_string()).filter(|key| !key.is_empty());
    }
    let asked = OF_SERVERS.get(guild_id, false, expressions::emojis(guild_id));
    let known = match asked.await {
        Ok(known) => known,
        Err(error) => {
            tracing::warn!(%error, guild_id, "emojis du serveur illisibles");
            return None;
        }
    };
    let emoji = known.iter().find(|emoji| emoji.id == key)?;
    let mark = if emoji.animated { "a" } else { "" };
    Some(format!("<{mark}:{}:{key}>", emoji.name))
}

/// The emoji shown beside the score.
pub(crate) async fn beside_score(guild_id: &str, settings: &KeptSettings) -> String {
    let shown = match settings.upvote_emojis.first() {
        Some(first) => written(guild_id, first).await,
        None => None,
    };
    shown.unwrap_or_else(|| USUAL.to_string())
}

/// Reacts to a message with the emojis of the votes, one at a time: one that Discord
/// refuses doesn't keep the others back.
pub async fn start_votes(
    guild_id: &str,
    settings: &KeptSettings,
    channel_id: &str,
    message_id: &str,
) {
    let emojis = settings.upvote_emojis.iter();
    for saved in emojis.chain(&settings.downvote_emojis) {
        let Some(emoji) = written(guild_id, saved).await else {
            continue;
        };
        if let Err(refusal) = messages::react(channel_id, message_id, &emoji).await {
            tracing::debug!(%refusal, message_id, emoji, "vote non amorcé");
        }
    }
}
