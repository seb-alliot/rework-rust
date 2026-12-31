//! `PATCH /starboard`: what gets on the starboard, from how many votes and where it goes.
//! A member just excluded loses the messages shown there.
use runique::prelude::{serde_json::json, *};

use crate::{
    STARBOARD,
    board::board_messages,
    configuration::{
        sent_settings::changes_in,
        settings::{shown_settings, tiers},
    },
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_scheduling::background::run_in_background;
use base_web::{request::JsonBody, response::Failure};
use entities_progression::starboard_config::{Column, Entity};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
};

/// `PATCH /starboard`. The module is turned on from the page of the modules, not here.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, STARBOARD).await?;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    if !(sent.is_object() || sent.is_array()) {
        return Err(Failure::wrong("api.payload_invalid"));
    }
    let mut changes = changes_in(&sent)?;
    if !changes.is_changed() {
        return Err(Failure::wrong("api.bday_empty"));
    }
    let before = search!(Entity => GuildId eq guild_id).first(db).await?;
    changes.guild_id = Set(guild_id.to_string());
    // The module runs: a server without settings lost the line its switch wrote.
    if before.is_none() {
        changes.enabled = Set(true);
    }
    let saved = create_or_change(db, changes, &[Column::GuildId]).await?;
    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, live_updates::STARBOARD);

    let before = before.and_then(|before| before.blocked_user_ids);
    let before = before.unwrap_or_default();
    let excluded = saved.blocked_user_ids.iter().flatten();
    let excluded: Vec<String> = excluded
        .filter(|user_id| !before.contains(user_id))
        .cloned()
        .collect();
    let mut details = format!(
        "Configuration Starlight mise à jour (seuil: {}).",
        saved.threshold
    );
    if !excluded.is_empty() {
        details.push_str(&format!(" Membres exclus : {}.", excluded.join(", ")));
        let (engine, guild_id) = (engine.clone(), guild_id.to_string());
        let board_id = saved.channel_id.clone();
        run_in_background("messages à la une des membres exclus", async move {
            let board_id = board_id.as_deref();
            board_messages::take_off_those_of(&engine.db, &guild_id, &excluded, board_id).await
        });
    }
    let entry = journal::Entry {
        module: "Starlight",
        action: "Sauvegarde configuration Starlight",
        details: &details,
        kind: "Manuel",
        channel_id: saved.channel_id.as_deref(),
    };
    journal::note(db, &member, entry).await;
    let tiers = tiers(&saved.tiers);
    let config = shown_settings(Some(&saved), &tiers);
    Ok(Json(json!({ "config": config })).into_response())
}
