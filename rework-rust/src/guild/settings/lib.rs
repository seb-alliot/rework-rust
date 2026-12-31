//! `PATCH /api/dashboard/guilds/{guild_id}/settings`: the channels, the roles and
//! the switches of a server. Only the fields sent change.
//!
//! What the dashboard keeps for itself is in `own_settings`, its sections in `sections`,
//! the ready-made sets of modules in `module_presets`.
mod changes;
pub mod kotbo_name;
pub mod module_presets;
mod own_settings;
mod routes;
pub mod sections;

use runique::{prelude::*, sea_orm::TransactionTrait, translation::t};

use base_database::server_part::ServerPart;
use base_discord::{DiscordError, server_content::server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, json_error},
};
use changes::Changes;
use entities_settings::dashboard_settings;
use guild_core::{access::InGuild, features, journal, not_found, save};
use guild_moderation::regulation::lock;
use guild_state as state;

pub use routes::routes;

/// The most shortcuts the side bar keeps.
const MAX_FAVORITES: usize = 80;

pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    // Saved at each change of server: the journal isn't for them.
    let only_favorites = body
        .as_object()
        .is_some_and(|fields| fields.keys().all(|key| key == "sidebarFavorites"));
    let Ok(changes) = serde_json::from_value::<Changes>(body) else {
        return Ok(json_error(
            StatusCode::BAD_REQUEST,
            &t("api.settings_invalid"),
        ));
    };
    let guild_id = member.guild_id.as_str();
    // A channel or a role of another server would send the bot there.
    if !are_chosen_on_server(&changes, guild_id).await? {
        return Ok(json_error(
            StatusCode::BAD_REQUEST,
            &t("api.choice_not_on_server"),
        ));
    }
    let Some(before) = lock::Rules::of_server(&engine.db, guild_id).await? else {
        return Ok(not_found());
    };
    if changes.message_template.is_some() || changes.sidebar_favorites.is_some() {
        // Creates the line when the dashboard was never opened.
        state::runtime(&engine.db, guild_id).await?;
    }

    let transaction = engine.db.begin().await?;
    features::change(&transaction, guild_id, changes.sections()).await?;
    dashboard_settings::Entity::update_many()
        .set(changes.of_dashboard())
        .filter(dashboard_settings::Column::GuildId.eq(guild_id))
        .exec(&transaction)
        .await?;
    let of_guild = changes.into_guild();
    if of_guild.is_changed() {
        save(&transaction, guild_id, of_guild).await?;
    }
    transaction.commit().await?;

    let followed = lock::follow(&engine.db, &before).await;
    // The settings are saved, whether the channels followed or not.
    forget_server_at_once(&engine, guild_id).await;
    followed?;
    if !only_favorites {
        journal::note(
            &engine.db,
            &member,
            journal::Entry {
                module: "Dashboard",
                action: "Sauvegarde paramètres globaux",
                details: "Paramètres globaux mis à jour.",
                kind: "Manuel",
                channel_id: None,
            },
        )
        .await;
    }
    Ok(Json(serde_json::json!({ "ok": true })).into_response())
}

/// Whether every channel and role chosen in `changes` is the server's. A
/// channel just created isn't in the kept answer yet: Discord is asked again.
async fn are_chosen_on_server(changes: &Changes, guild_id: &str) -> Result<bool, DiscordError> {
    if changes.chosen_channels().next().is_none() && changes.chosen_roles().next().is_none() {
        return Ok(true);
    }
    let kept = server::server(guild_id).await?;
    if (*kept)
        .as_ref()
        .is_some_and(|server| changes.are_all_on(server))
    {
        return Ok(true);
    }
    let fresh = server::ask_server(guild_id).await?;
    Ok(fresh.is_some_and(|server| changes.are_all_on(&server)))
}
