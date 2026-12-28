//! The sanctions given.
use entities_sanctions::sanction::SanctionStatus;
use runique::prelude::Serialize;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};

use crate::MAX;
use base_writing::format::iso_date;
use entities_sanctions::sanction;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLatest {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: entities_sanctions::sanction::SanctionType,
    pub status: SanctionStatus,
    pub target_user_id: String,
    pub target_tag: String,
    pub moderator_user_id: String,
    pub moderator_tag: String,
    pub reason: String,
    pub duration_seconds: Option<i32>,
    pub weight: i32,
    pub expires_at: Option<String>,
    pub created_at: String,
    pub resolved_at: Option<String>,
    pub resolution_note: Option<String>,
    pub archived_at: Option<String>,
    pub archive_reason: Option<String>,
    pub appealable: bool,
    pub appeal_lock_reason: Option<String>,
}

/// The latest sanctions.
pub async fn latest(db: &ADb, guild_id: &str) -> Result<Vec<ShownLatest>, DbErr> {
    let sanctions = search!(sanction::Entity => GuildId eq guild_id, desc CreatedAt)
        .limit(MAX)
        .all(db)
        .await?;
    Ok(sanctions
        .into_iter()
        .map(|entry| {
            let target = entry
                .target_tag
                .unwrap_or_else(|| tf("api.unnamed_user", &[&entry.target_user_id]));
            let moderator = entry
                .moderator_tag
                .unwrap_or_else(|| tf("api.unnamed_moderator", &[&entry.moderator_user_id]));
            ShownLatest {
                id: entry.id,
                kind: entry.kind,
                status: entry.status,
                target_user_id: entry.target_user_id,
                target_tag: target,
                moderator_user_id: entry.moderator_user_id,
                moderator_tag: moderator,
                reason: entry.reason,
                duration_seconds: entry.duration_seconds,
                weight: entry.weight,
                expires_at: entry.expires_at.as_ref().map(iso_date),
                created_at: iso_date(&entry.created_at),
                resolved_at: entry.resolved_at.as_ref().map(iso_date),
                resolution_note: entry.resolution_note,
                archived_at: entry.archived_at.as_ref().map(iso_date),
                archive_reason: entry.archive_reason,
                appealable: entry.appealable,
                appeal_lock_reason: entry.appeal_lock_reason,
            }
        })
        .collect())
}
