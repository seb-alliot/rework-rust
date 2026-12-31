//! The banned words, which watch over the messages while AegisAI is out of reach.
use runique::prelude::*;

use base_memory::short_memory::ShortMemory;
use guild_automod::banned_text::{BannedWords, Lists};

const FRESH_FOR: Duration = Duration::from_secs(60);

static WORDS: LazyLock<ShortMemory<BannedWords>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

/// Whether `text` has one of the words of the server, or of those of every server.
pub async fn are_in(db: &ADb, guild_id: &str, text: &str) -> Result<bool, DbErr> {
    let words = BannedWords::of(db, guild_id, Lists::BOTH);
    let words = WORDS.recent(guild_id, words).await?;
    Ok(words.are_in(text))
}
