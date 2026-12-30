//! The templates as the command names them.
use runique::{db::sql_dialect::like_pattern, prelude::*};

use base_database::data_server::data_server;
use entities_community_life::giveaway_template::{Column, Entity, Model};

/// The template `name`, whatever its capitals.
pub async fn named(db: &ADb, guild_id: &str, name: &str) -> Result<Option<Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(Entity => GuildId eq data_id)
        .filter(Column::Name.ilike(like_pattern("", name.trim(), "")))
        .first(db)
        .await
}

/// The name and the prize of each template, by name.
pub async fn names(db: &ADb, guild_id: &str) -> Result<Vec<(String, String)>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(Entity => GuildId eq data_id, asc Name)
        .into_select()
        .select_only()
        .columns([Column::Name, Column::Prize])
        .into_tuple()
        .all(db)
        .await
}
