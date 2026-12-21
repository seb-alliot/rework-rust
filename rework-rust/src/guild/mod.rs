//! A Discord server and its dashboard.
pub mod absences;
pub mod access;
pub mod automod;
pub mod backups;
pub mod channels;
pub mod doing_lists;
pub mod economy;
pub mod events;
mod features;
mod journal;
pub mod language;
pub mod lotteries;
pub mod mcp_keys;
pub mod members;
pub mod message_logs;
pub mod moderation;
pub mod modules;
pub mod network;
pub mod onboarding;
pub mod outgoing_webhooks;
pub mod planning_reminders;
pub mod preferences;
pub mod prestige;
pub mod quests;
pub mod raid_protection;
pub mod recruitment_forms;
pub mod settings;
pub mod setup;
pub mod simulation;
mod staff;
pub mod state;
pub mod timezone;
pub mod update_channel;
pub mod welcome_experiments;
pub mod workflows;

use runique::prelude::*;
use runique::translation::t;

use crate::{
    common::{db::now, response::json_error},
    entities::guild,
};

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
            updated_at: Set(now()),
            ..changes
        })
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(saved.rows_affected > 0)
}
