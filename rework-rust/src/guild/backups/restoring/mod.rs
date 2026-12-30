//! `POST /backups/{backup_id}/restore`: a copy put back on the server. It writes over
//! what is there; nothing is removed.
//!
//! It takes minutes: the answer only says that it started.
mod channels;
mod expressions;
mod members;
mod messages;
mod new_ids;
mod roles;

use runique::prelude::serde_json::{self, json};
use runique::{prelude::*, translation::t};

use super::{BackupInPath, enter, find_backup, kotbo_settings, note, saved_server::SavedServer};
use base_bot::told::live_updates::{STATE, tell_pages};
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{ask_member, read_again},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_settings::server_backup::Model;
use guild_core::{access::InGuild, server_tasks::Task};
use new_ids::NewIds;

/// Two copies put back at once would make every role and channel twice: one at
/// a time on a server, from here or from the `/backup` command of the bot.
const TASK: &str = "restore";

/// `POST /backups/{backup_id}/restore`
pub async fn start_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BackupInPath { backup_id }): Path<BackupInPath>,
) -> Result<Response, Failure> {
    start(&engine, &member, &backup_id).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "started": true }))).into_response())
}

/// Starts putting the copy back.
pub async fn start(engine: &AEngine, member: &InGuild, backup_id: &str) -> Result<(), Failure> {
    enter(member).await?;
    check_is_administrator(member).await?;
    let mut backup = find_backup(&engine.db, member, backup_id).await?;
    let saved: SavedServer = serde_json::from_value(backup.data.take()).map_err(|error| {
        tracing::warn!(%error, backup_id, "sauvegarde illisible");
        Failure::refused(StatusCode::BAD_REQUEST, &t("api.backup_damaged"))
    })?;
    let Ok(task) = Task::start(engine, TASK, &member.guild_id, TASK).await else {
        let why = t("api.backup_being_restored");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let (engine, member) = (engine.clone(), member.clone());
    tokio::spawn(async move {
        let guild_id = member.guild_id.as_str();
        task.during(put_back(&engine, guild_id, &backup, saved))
            .await;
        let details = format!(
            "Nom: {} | Créé par: {} | Date création: {}",
            backup.name,
            backup.created_by_username,
            iso_date(&backup.created_at)
        );
        let name = backup.name.clone();
        note(
            &engine.db,
            &member,
            "Restauration sauvegarde",
            name,
            &details,
        )
        .await;
        tell_pages(guild_id, STATE);
    });
    Ok(())
}

/// Roles and permissions are made again without the lock on administrator permissions,
/// and who manages the server may import a file written by hand: Discord's own
/// Administrator permission is asked for.
async fn check_is_administrator(member: &InGuild) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    let server = read_again(guild_id).await?;
    let here = ask_member(guild_id, &member.session.user_id).await?;
    let is_administrator = match (&*server, &here) {
        (Some(server), Some(here)) => server.grants(here, ADMINISTRATOR),
        _ => false,
    };
    if is_administrator {
        return Ok(());
    }
    let why = t("api.backup_restore_administrator_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// One part after the other: the channels need the new roles, the messages the new
/// channels, and the settings name them all. What can't be put back is skipped.
async fn put_back(engine: &AEngine, guild_id: &str, backup: &Model, saved: SavedServer) {
    tracing::info!(guild_id, backup_id = backup.id, "restauration lancée");
    let mut ids = NewIds::default();
    if backup.include_roles {
        roles::put_back(guild_id, &saved.roles, &mut ids).await;
    }
    if backup.include_emojis {
        expressions::put_emojis_back(guild_id, &saved.emojis).await;
    }
    if backup.include_stickers {
        expressions::put_stickers_back(guild_id, &saved.stickers).await;
    }
    if backup.include_channels {
        channels::put_back(guild_id, &saved, &mut ids).await;
    }
    if backup.include_members {
        members::put_back(guild_id, &saved.members, backup.include_roles, &ids).await;
    }
    if backup.include_messages {
        let messages = saved.messages.as_deref().unwrap_or_default();
        messages::put_back(guild_id, messages, &ids).await;
    }
    // Last: the settings name roles and channels that were perhaps just made.
    if let Some(settings) = saved.kotbo {
        match ids.written_in(settings) {
            Ok(settings) => {
                let (done, failed) = kotbo_settings::put_back(&engine.db, guild_id, settings).await;
                tracing::info!(guild_id, done, failed, "réglages de Kotbo restaurés");
            }
            Err(error) => tracing::error!(%error, guild_id, "réglages de Kotbo illisibles"),
        }
    }
    forget_server_at_once(engine, guild_id).await;
    if let Err(error) = read_again(guild_id).await {
        tracing::warn!(%error, guild_id, "serveur illisible après sa restauration");
    }
    tracing::info!(guild_id, backup_id = backup.id, "restauration terminée");
}
