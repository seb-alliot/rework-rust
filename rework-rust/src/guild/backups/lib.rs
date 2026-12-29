//! `/api/dashboard/guilds/{guild_id}/backups`: the copies kept of a server,
//! for its administrators only.
//!
//! Importing a file stays with the bot, which checks what it holds; so does
//! working out what a restoration would change.
pub mod copying;
pub mod export;
mod kotbo_settings;
pub mod restoring;
mod routes;
mod saved_server;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::iso_date;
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
    let backup = search!(Entity => Id eq id).first(db).await?;
    let backup = backup.ok_or_else(not_found)?;
    check_owner(member, &backup.guild_id)?;
    Ok(backup)
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.backup_not_found"))
}

fn check_owner(member: &InGuild, guild_id: &str) -> Result<(), Failure> {
    if guild_id == member.guild_id {
        return Ok(());
    }
    let why = t("api.backup_of_another_server");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

async fn note(db: &ADb, member: &InGuild, action: &str, name: String, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, member, entry, name).await;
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
    let backups = search!(Entity => GuildId eq member.guild_id.as_str(), desc CreatedAt)
        .all(db)
        .await?;

    let backups: Vec<_> = backups.iter().map(backup_as_json).collect();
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
    // Not the copy itself, which weighs what the server does.
    let backup: Option<(String, String, String, NaiveDateTime)> =
        Entity::find_by_id(backup_id.as_str())
            .select_only()
            .columns([
                Column::GuildId,
                Column::Name,
                Column::CreatedByUsername,
                Column::CreatedAt,
            ])
            .into_tuple()
            .one(db)
            .await?;
    let (guild_id, name, created_by, created_at) = backup.ok_or_else(not_found)?;
    check_owner(&member, &guild_id)?;

    Entity::delete_by_id(backup_id).exec(db).await?;

    let details = format!(
        "Nom: {name} | Créé par: {created_by} | Date création: {}",
        iso_date(&created_at)
    );
    note(db, &member, "Suppression sauvegarde", name, &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedBackup<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    data: &'a Value,
    include_messages: bool,
    include_members: bool,
    include_roles: bool,
    include_channels: bool,
    include_emojis: bool,
    include_stickers: bool,
    created_by_user_id: &'a str,
    created_by_username: &'a str,
    created_by_tag: Option<&'a str>,
    server_name: &'a str,
    server_icon: Option<&'a str>,
    size_bytes: i32,
    roles_count: i32,
    channels_count: i32,
    members_count: i32,
    messages_count: i32,
    emojis_count: i32,
    stickers_count: i32,
    is_preset: bool,
    preset_tags: &'a [String],
    created_at: String,
    updated_at: String,
}

fn backup_as_json(backup: &Model) -> ListedBackup<'_> {
    ListedBackup {
        id: &backup.id,
        guild_id: &backup.guild_id,
        name: &backup.name,
        description: backup.description.as_deref(),
        data: &backup.data,
        include_messages: backup.include_messages,
        include_members: backup.include_members,
        include_roles: backup.include_roles,
        include_channels: backup.include_channels,
        include_emojis: backup.include_emojis,
        include_stickers: backup.include_stickers,
        created_by_user_id: &backup.created_by_user_id,
        created_by_username: &backup.created_by_username,
        created_by_tag: backup.created_by_tag.as_deref(),
        server_name: &backup.server_name,
        server_icon: backup.server_icon.as_deref(),
        size_bytes: backup.size_bytes,
        roles_count: backup.roles_count,
        channels_count: backup.channels_count,
        members_count: backup.members_count,
        messages_count: backup.messages_count,
        emojis_count: backup.emojis_count,
        stickers_count: backup.stickers_count,
        is_preset: backup.is_preset,
        preset_tags: backup.preset_tags.as_deref().unwrap_or_default(),
        created_at: iso_date(&backup.created_at),
        updated_at: iso_date(&backup.updated_at),
    }
}
