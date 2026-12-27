//! The language a server chose for the bot.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::shared_with_bot;
use base_database::db::read_column;
use entities_servers::guild;

/// The only part read of the line the bot keeps.
#[derive(Deserialize)]
struct KeptServer {
    #[serde(default)]
    language: Value,
}

/// The language chosen on the server (`fr`, `en`…); `None` without a choice.
///
/// The bot keeps the whole line of the server a minute in Redis, under
/// `guild:{id}:config` (`getCachedGuild`): it is read there first, then in the
/// database. Nothing is written under that key, where the bot expects the
/// whole line as Prisma gives it.
pub async fn chosen(engine: &AEngine, guild_id: &str) -> Option<String> {
    let key = format!("guild:{guild_id}:config");
    if let Some(server) = shared_with_bot::kept_as::<KeptServer>(engine, &key).await {
        return match server.language {
            Value::String(language) => Some(language),
            _ => None,
        };
    }
    let chosen: Result<Option<Option<String>>, DbErr> = read_column::<guild::Entity, _>(
        &engine.db,
        guild::Column::Language,
        (guild::Column::Id, guild_id),
    )
    .await;
    chosen.ok().flatten().flatten()
}
