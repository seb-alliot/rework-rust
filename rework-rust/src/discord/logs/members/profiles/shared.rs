//! What a member wrote of themselves on another server (`memberProfileSync.ts`).
use runique::prelude::*;

use base_database::db::now;
use entities_servers::member_profile::{Column, Entity};
use guild_core::network::data_server;

/// Their description and who may read it, for a profile that has none yet.
pub async fn take_from_elsewhere(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let elsewhere: Option<(Option<String>, bool)> = search!(Entity =>
        UserId eq user_id, GuildId ne data_id.as_str(), Bio not_null, desc UpdatedAt)
    .into_select()
    .select_only()
    .columns([Column::Bio, Column::IsProfilePrivate])
    .into_tuple()
    .one(db)
    .await?;
    let Some((Some(bio), is_private)) = elsewhere else {
        return Ok(());
    };
    Entity::update_many()
        .col_expr(Column::Bio, Expr::value(bio))
        .col_expr(Column::IsProfilePrivate, Expr::value(is_private))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Bio.is_null())
        .exec(db)
        .await?;
    Ok(())
}
