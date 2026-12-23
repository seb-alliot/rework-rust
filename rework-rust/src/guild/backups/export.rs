//! `GET /backups/{backup_id}/export`: a backup as a file to keep elsewhere,
//! in the form the import reads back.
use runique::prelude::serde_json::json;
use runique::{axum::http::header, prelude::*};

use super::{BackupInPath, enter, found, note};
use crate::{
    common::{db::now, format::iso_date, response::Failure},
    entities::server_backup::Model,
    guild::access::InGuild,
};

/// The version of the file's form, which the import checks.
const FORM: &str = "1.0";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BackupInPath { backup_id }): Path<BackupInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member).await?;
    let backup = found(db, &member, &backup_id).await?;

    let file = serde_json::to_string_pretty(&exported(&backup))?;

    let details = format!(
        "Nom: {} | Taille: {} bytes | Rôles: {} | Salons: {} | Membres: {}",
        backup.name,
        backup.size_bytes,
        backup.roles_count,
        backup.channels_count,
        backup.members_count
    );
    note(db, &member, "Export sauvegarde", &backup, &details).await;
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

fn exported(backup: &Model) -> serde_json::Value {
    json!({
        "version": FORM,
        "exportedAt": iso_date(&now()),
        "backup": {
            "name": backup.name,
            "description": backup.description,
            "serverName": backup.server_name,
            "serverIcon": backup.server_icon,
            "createdByUserId": backup.created_by_user_id,
            "createdByUsername": backup.created_by_username,
            "createdByTag": backup.created_by_tag,
            "createdAt": iso_date(&backup.created_at),
            "data": backup.data,
            "options": {
                "includeMessages": backup.include_messages,
                "includeMembers": backup.include_members,
                "includeRoles": backup.include_roles,
                "includeChannels": backup.include_channels,
                "includeEmojis": backup.include_emojis,
                "includeStickers": backup.include_stickers,
            },
            "stats": {
                "rolesCount": backup.roles_count,
                "channelsCount": backup.channels_count,
                "membersCount": backup.members_count,
                "messagesCount": backup.messages_count,
                "emojisCount": backup.emojis_count,
                "stickersCount": backup.stickers_count,
                "sizeBytes": backup.size_bytes,
            },
        },
    })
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
