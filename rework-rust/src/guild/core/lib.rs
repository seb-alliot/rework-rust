//! A Discord server and its dashboard.
pub mod access;
pub mod announcement_channel;
pub mod features;
pub mod free_plan;
pub mod journal;
pub mod language;
pub mod leaderboards;
pub mod mcp;
pub mod mirrored_events;
pub mod modules;
pub mod network;
pub mod notifications;
pub mod placeholders;
pub mod provisioning;
pub mod public_page;
pub mod role_grants;
mod routes;
pub mod server_tasks;
pub mod staff_rows;
pub mod staff_server;
pub mod timezone;
pub mod user;
pub mod wrapped;

pub use routes::routes;
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;
use runique::translation::t;

use base_database::db::now;
use base_web::response::json_error;
use entities_servers::guild;

pub fn not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, &t("api.guild_not_found"))
}

/// Writes the fields set in `changes`; `false` for a server the database
/// doesn't know.
pub async fn save<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    changes: guild::ActiveModel,
) -> Result<bool, DbErr> {
    let saved = guild::Entity::update_many()
        .set(guild::ActiveModel {
            updated_at: Set(now()),
            ..changes
        })
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(saved.rows_affected > 0)
}

/// Holds the server until the transaction ends: two requests at once could each pass
/// a check that only one of them should.
pub async fn hold_server(transaction: &DatabaseTransaction, guild_id: &str) -> Result<(), DbErr> {
    guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    Ok(())
}
