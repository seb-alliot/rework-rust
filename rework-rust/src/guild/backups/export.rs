//! `GET /backups/{backup_id}/export`: a backup as a file to keep elsewhere,
//! in the form the import reads back.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{axum::http::header, prelude::*};

use super::{BackupInPath, enter, find_backup, note};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_settings::server_backup::Model;
use guild_core::access::InGuild;

/// The version of the file's form, which the import checks.
const FORM: &str = "1.0";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BackupInPath { backup_id }): Path<BackupInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member).await?;
    let backup = find_backup(db, &member, &backup_id).await?;

    let file = serde_json::to_string_pretty(&exported(&backup))?;

    let details = format!(
        "Nom: {} | Taille: {} bytes | Rôles: {} | Salons: {} | Membres: {}",
        backup.name,
        backup.size_bytes,
        backup.roles_count,
        backup.channels_count,
        backup.members_count
    );
    note(
        db,
        &member,
        "Export sauvegarde",
        backup.name.clone(),
        &details,
    )
    .await;
    let headers = [
        (header::CONTENT_TYPE, "application/json".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"{}_backup.json\"",
                file_name(&backup.name)
            ),
        ),
    ];
    Ok((headers, file).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExported<'a> {
    pub version: &'a str,
    pub exported_at: String,
    pub backup: ShownExportedBackup<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExportedBackup<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub server_name: &'a str,
    pub server_icon: Option<&'a str>,
    pub created_by_user_id: &'a str,
    pub created_by_username: &'a str,
    pub created_by_tag: Option<&'a str>,
    pub created_at: String,
    pub data: &'a Value,
    pub options: ShownExportedBackupOptions,
    pub stats: ShownExportedBackupStats,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExportedBackupStats {
    pub roles_count: i32,
    pub channels_count: i32,
    pub members_count: i32,
    pub messages_count: i32,
    pub emojis_count: i32,
    pub stickers_count: i32,
    pub size_bytes: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExportedBackupOptions {
    pub include_messages: bool,
    pub include_members: bool,
    pub include_roles: bool,
    pub include_channels: bool,
    pub include_emojis: bool,
    pub include_stickers: bool,
}

fn exported(backup: &Model) -> ShownExported<'_> {
    ShownExported {
        version: FORM,
        exported_at: iso_date(&now()),
        backup: ShownExportedBackup {
            name: &backup.name,
            description: backup.description.as_deref(),
            server_name: &backup.server_name,
            server_icon: backup.server_icon.as_deref(),
            created_by_user_id: &backup.created_by_user_id,
            created_by_username: &backup.created_by_username,
            created_by_tag: backup.created_by_tag.as_deref(),
            created_at: iso_date(&backup.created_at),
            data: &backup.data,
            options: ShownExportedBackupOptions {
                include_messages: backup.include_messages,
                include_members: backup.include_members,
                include_roles: backup.include_roles,
                include_channels: backup.include_channels,
                include_emojis: backup.include_emojis,
                include_stickers: backup.include_stickers,
            },
            stats: ShownExportedBackupStats {
                roles_count: backup.roles_count,
                channels_count: backup.channels_count,
                members_count: backup.members_count,
                messages_count: backup.messages_count,
                emojis_count: backup.emojis_count,
                stickers_count: backup.stickers_count,
                size_bytes: backup.size_bytes,
            },
        },
    }
}

/// The name of the backup with only what any file system accepts: unaccented
/// letters and digits. A character a browser counts twice gives two `_`, as
/// the bot writes it.
fn file_name(name: &str) -> String {
    let mut written = String::with_capacity(name.len());
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            written.push(character);
        } else {
            written.extend(std::iter::repeat_n('_', character.len_utf16()));
        }
    }
    written
}
