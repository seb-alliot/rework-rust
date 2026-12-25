//! A Discord server and its dashboard.
pub mod access;
pub mod features;
pub mod journal;
pub mod language;
pub mod leaderboards;
pub mod mcp;
pub mod modules;
pub mod network;
pub mod notifications;
mod routes;
pub mod staff_rows;
pub mod timezone;
pub mod user;
pub mod wrapped;

pub use routes::routes;
use runique::prelude::*;
use runique::translation::t;

use base::common::{database::db::now, web::response::json_error};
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
