//! A Discord server and its dashboard.
pub mod access;
pub mod channels;
mod features;
mod journal;
pub mod language;
mod moderation;
pub mod modules;
pub mod onboarding;
pub mod preferences;
pub mod settings;
pub mod setup;
mod staff;
pub mod state;
pub mod timezone;

use runique::prelude::*;
use runique::translation::t;

use crate::{common::response::json_error, entities::guild};

fn not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, &t("api.guild_not_found"))
}

/// Writes the fields set in `changes`; `false` for a server the database
/// doesn't know.
async fn save<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    changes: guild::ActiveModel,
) -> Result<bool, DbErr> {
    let saved = guild::Entity::update_many()
        .set(guild::ActiveModel {
            updated_at: Set(Utc::now()),
            ..changes
        })
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(saved.rows_affected > 0)
}
