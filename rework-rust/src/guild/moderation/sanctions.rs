//! The sanctions given.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::MAX;
use crate::{common::format::iso_date, entities::sanction};

/// The latest sanctions.
pub async fn latest(db: &ADb, guild_id: &str) -> Result<Vec<Value>, DbErr> {
    let sanctions = search!(sanction::Entity => GuildId eq guild_id, desc CreatedAt)
        .limit(MAX)
        .all(db)
        .await?;
    Ok(sanctions
        .into_iter()
        .map(|entry| {
            let target = entry
                .target_tag
                .unwrap_or_else(|| format!("Utilisateur {}", entry.target_user_id));
            let moderator = entry
                .moderator_tag
                .unwrap_or_else(|| format!("Modérateur {}", entry.moderator_user_id));
            json!({
                "id": entry.id,
                "type": entry.kind,
                "status": entry.status,
                "targetUserId": entry.target_user_id,
                "targetTag": target,
                "moderatorUserId": entry.moderator_user_id,
                "moderatorTag": moderator,
                "reason": entry.reason,
                "durationSeconds": entry.duration_seconds,
                "weight": entry.weight,
                "expiresAt": entry.expires_at.as_ref().map(iso_date),
                "createdAt": iso_date(&entry.created_at),
                "resolvedAt": entry.resolved_at.as_ref().map(iso_date),
                "resolutionNote": entry.resolution_note,
                "archivedAt": entry.archived_at.as_ref().map(iso_date),
                "archiveReason": entry.archive_reason,
                "appealable": entry.appealable,
                "appealLockReason": entry.appeal_lock_reason,
            })
        })
        .collect())
}
