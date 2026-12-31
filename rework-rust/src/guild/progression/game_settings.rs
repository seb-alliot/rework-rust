//! The settings of the game of a server.
use runique::prelude::*;

use entities_games::economy_config::{ActiveModel, Entity, Model};

/// The settings of a server, written with the defaults of the database the
/// first time they are read. Two requests may write them at once: the second
/// one changes nothing.
pub async fn of_server(db: &ADb, data_id: &str) -> Result<Model, DbErr> {
    if let Some(settings) = search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
    {
        return Ok(settings);
    }
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.to_string()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("economy_configs {data_id}")))
}
