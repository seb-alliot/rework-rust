//! `/api/dashboard/guilds/{guild_id}/backups`: the copies kept of a server,
//! for its administrators only.
//!
//! Taking a backup and restoring one stay with the bot, which reads and writes
//! the server on Discord; so does importing a file, which it checks against
//! the plan of the server.
pub mod export;
mod routes;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        web::response::Failure,
        writing::format::{iso_date, merged},
    },
    discord::server_content::server,
};
use entities_settings::server_backup::{Column, Entity, Model};
use guild_core::{access::InGuild, features::sections, journal};

const JOURNAL: &str = "Sauvegardes";

#[derive(Deserialize)]
pub struct BackupInPath {
    backup_id: String,
}

/// Refuses who doesn't administer the server, and a server the bot isn't in.
async fn enter(member: &InGuild) -> Result<(), Failure> {
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    if server::server(&member.guild_id).await?.is_none() {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(())
}

/// The backup `id`, refused when it is another server's.
async fn find_backup(db: &ADb, member: &InGuild, id: &str) -> Result<Model, Failure> {
    let Some(backup) = Entity::find_by_id(id).one(db).await? else {
        let why = t("api.backup_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if backup.guild_id != member.guild_id {
        let why = t("api.backup_of_another_server");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Ok(backup)
}

async fn note(db: &ADb, member: &InGuild, action: &str, backup: &Model, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, member, entry, backup.name.clone()).await;
}

/// `GET /backups`: every backup with what it holds, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member).await?;

    // A backup holds roles and channels of this server: it stays its own in
    // a network.
    let backups = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;

    let backups: Vec<Value> = backups.into_iter().map(backup_as_json).collect();
    Ok(Json(backups).into_response())
}

/// `DELETE /backups/{backup_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BackupInPath { backup_id }): Path<BackupInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member).await?;
    let backup = find_backup(db, &member, &backup_id).await?;

    Entity::delete_by_id(backup_id).exec(db).await?;

    let details = format!(
        "Nom: {} | Créé par: {} | Date création: {}",
        backup.name,
        backup.created_by_username,
        iso_date(&backup.created_at)
    );
    note(db, &member, "Suppression sauvegarde", &backup, &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

fn backup_as_json(backup: Model) -> Value {
    merged([
        json!({
            "id": backup.id,
            "guildId": backup.guild_id,
            "name": backup.name,
            "description": backup.description,
            "data": backup.data,
            "includeMessages": backup.include_messages,
            "includeMembers": backup.include_members,
            "includeRoles": backup.include_roles,
            "includeChannels": backup.include_channels,
            "includeEmojis": backup.include_emojis,
            "includeStickers": backup.include_stickers,
            "createdByUserId": backup.created_by_user_id,
            "createdByUsername": backup.created_by_username,
            "createdByTag": backup.created_by_tag,
        }),
        json!({
            "serverName": backup.server_name,
            "serverIcon": backup.server_icon,
            "sizeBytes": backup.size_bytes,
            "rolesCount": backup.roles_count,
            "channelsCount": backup.channels_count,
            "membersCount": backup.members_count,
            "messagesCount": backup.messages_count,
            "emojisCount": backup.emojis_count,
            "stickersCount": backup.stickers_count,
            "isPreset": backup.is_preset,
            "presetTags": backup.preset_tags.unwrap_or_default(),
            "createdAt": iso_date(&backup.created_at),
            "updatedAt": iso_date(&backup.updated_at),
        }),
    ])
}
