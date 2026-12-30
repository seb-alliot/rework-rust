//! The filters of a server, asked at every message.
use runique::{
    aliases::ADb,
    prelude::{Arc, DbErr, Duration, LazyLock},
};

use super::short_memory::ShortMemory;
use entities_protection::auto_mod_config::Model;
use guild_automod::filters::of_server;

/// A change made on the dashboard is followed after this long.
const FRESH_FOR: Duration = Duration::from_secs(5);

static FILTERS: LazyLock<ShortMemory<Model>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

/// Its own, even inside a network.
pub async fn filters_of(db: &ADb, guild_id: &str) -> Result<Arc<Model>, DbErr> {
    if let Some(filters) = FILTERS.recall(guild_id) {
        return Ok(filters);
    }
    Ok(FILTERS.keep(guild_id, of_server(db, guild_id).await?))
}

/// Whether one of the filters judged here is on.
pub fn is_any_on(filters: &Model) -> bool {
    filters.preventive_slowmode_enabled
        || filters.spam_enabled
        || filters.links_enabled
        || filters.caps_enabled
        || filters.hate_symbols_enabled
        || filters.emojis_enabled
        || filters.mentions_enabled
        || filters.anti_everyone_enabled
}
