//! What time does to the record: the old warnings go to the archives by themselves, where
//! the server asked for it, and the deleted sanctions are erased for good.
// Bot: sanctionArchiveService.ts, `purgeOldSanctionDeletions` and `runWarnAutoArchive`.
use runique::{chrono::TimeDelta, prelude::*};

use base_database::db::now;
use entities_sanctions::{
    sanction::{ActiveModel, Column, Entity, SanctionType},
    sanction_deletion as deletion,
};
use entities_servers::guild;
use guild_core::network::data_server_of;

/// How long a deleted sanction can still be brought back.
const DELETED_KEPT: TimeDelta = TimeDelta::days(90);
/// The most warnings of a server archived in a day.
const AT_ONCE: u64 = 500;
/// Who archives, when nobody did.
const BY_ITSELF: &str = "system";

pub async fn erase_deleted(db: &ADb) -> Result<(), DbErr> {
    deletion::Entity::delete_many()
        .filter(deletion::Column::DeletedAt.lt(now() - DELETED_KEPT))
        .exec(db)
        .await?;
    Ok(())
}

pub async fn archive(db: &ADb) -> Result<(), DbErr> {
    let servers: Vec<(String, i32)> = search!(guild::Entity => WarnAutoArchiveDays gt 0)
        .into_select()
        .select_only()
        .columns([guild::Column::Id, guild::Column::WarnAutoArchiveDays])
        .into_tuple()
        .all(db)
        .await?;
    for (guild_id, days) in servers {
        let archived = archive_on(db, &guild_id, days).await?;
        if archived > 0 {
            tracing::info!(guild_id, archived, days, "avertissements archivés");
        }
    }
    Ok(())
}

async fn archive_on(db: &ADb, guild_id: &str, days: i32) -> Result<u64, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let before = now() - TimeDelta::days(i64::from(days));
    let old: Vec<String> = search!(Entity =>
        GuildId eq data_id, Kind eq SanctionType::Warn, ArchivedAt isnull,
        CreatedAt lt before)
    .into_select()
    .select_only()
    .column(Column::Id)
    .limit(AT_ONCE)
    .into_tuple()
    .all(db)
    .await?;
    if old.is_empty() {
        return Ok(0);
    }
    let archived = ActiveModel {
        archived_at: Set(Some(now())),
        archived_by_user_id: Set(Some(BY_ITSELF.to_string())),
        archive_reason: Set(Some(format!("Expiration automatique après {days} jours"))),
        updated_at: Set(now()),
        ..Default::default()
    };
    let done = Entity::update_many()
        .set(archived)
        .filter(Column::Id.is_in(old))
        .exec(db)
        .await?;
    Ok(done.rows_affected)
}
