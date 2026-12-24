//! A Discord server and its dashboard.
pub mod absences;
pub mod access;
pub mod analytics;
pub mod automod;
pub mod backups;
pub mod birthdays;
pub mod campaigns;
pub mod channels;
pub mod clans;
pub mod community_site;
pub mod custom_domains;
pub mod custom_forms;
pub mod discord_logs;
pub mod doing_lists;
pub mod drops;
pub mod economy;
pub mod events;
pub(crate) mod features;
pub mod fun;
pub mod giveaways;
pub mod home;
pub(crate) mod journal;
pub mod language;
mod leaderboards;
pub mod leveling;
pub mod lotteries;
pub mod mcp;
pub mod mcp_keys;
pub mod members;
pub mod message_logs;
pub mod moderation;
pub mod modules;
pub mod network;
pub mod news;
pub mod notifications;
pub mod onboarding;
pub mod outgoing_webhooks;
pub mod planning_reminders;
pub mod preferences;
pub mod prestige;
pub mod public_pages;
pub mod quests;
pub mod raid_protection;
pub mod reaction_roles;
pub mod recruitment;
pub mod recruitment_forms;
pub mod reputation;
pub mod scheduled_tasks;
pub mod settings;
pub mod setup;
pub mod simulation;
pub mod social_follows;
pub mod staff;
pub mod staff_server;
pub mod starboard;
pub mod state;
pub mod suggestions;
pub mod tickets;
pub mod timezone;
pub mod tournaments;
pub mod tutoring;
pub mod update_channel;
pub mod welcome;
pub mod welcome_experiments;
pub mod wellbeing;
pub mod workflows;
pub mod wrapped;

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
