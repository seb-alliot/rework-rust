//! The words a server bans, its own and those of Kotbo, looked for in a text.
use runique::prelude::*;

use guild_automod::banned_text::{BannedWords, Lists};

/// Whether `text` has one of them. When they can't be read, nothing is held back.
pub async fn are_in(db: &ADb, guild_id: &str, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    match BannedWords::of(db, guild_id, Lists::BOTH).await {
        Ok(words) => words.are_in(text),
        Err(error) => {
            tracing::error!(%error, guild_id, "mots interdits illisibles");
            false
        }
    }
}
