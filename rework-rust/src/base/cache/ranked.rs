//! The settings of a server's ranking.
use runique::{prelude::*, utils::aliases::ADb};

use entities_progression::ranked_config;

/// The settings of the ranking for the server whose data is `data_id`; `None`
/// for one that never opened it, which then follows the usual ones.
///
/// The bot keeps that line a minute in Redis, under
/// `guild:{id}:ranked_config` (`getOrCreateRankedConfig`), emptied after each
/// write. Here the database is read each time, for now.
pub async fn settings(db: &ADb, data_id: &str) -> Result<Option<ranked_config::Model>, DbErr> {
    search!(ranked_config::Entity => GuildId eq data_id.to_string())
        .first(db)
        .await
}
