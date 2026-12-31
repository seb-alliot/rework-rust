//! Clearing the record of a member, or of the whole server. What still runs on Discord
//! stays, and the rest goes to the bin.
// Bot: sanctionArchiveService.ts, `listClearableSanctionIds` and `clearCasier`.
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::delete;
use crate::applied_sanctions::Person;
use entities_sanctions::sanction::{Column, Entity, SanctionStatus, SanctionType};
use guild_core::network::data_server_of;

const AT_ONCE: usize = 500;

/// The ones whose effect lasts.
const ONGOING: [SanctionType; 4] = [
    SanctionType::Ban,
    SanctionType::TempBan,
    SanctionType::Timeout,
    SanctionType::Jail,
];

/// Those that can be cleared, of `user_id` or of everybody.
fn clearable(user_id: Option<&str>) -> Condition {
    let runs = Condition::all()
        .add(Column::Status.eq(SanctionStatus::Active))
        .add(Column::Kind.is_in(ONGOING));
    let theirs = user_id.map(|user_id| Column::TargetUserId.eq(user_id));
    Condition::all().add(runs.not()).add_option(theirs)
}

pub async fn count_clearable(
    db: &ADb,
    guild_id: &str,
    user_id: Option<&str>,
) -> Result<u64, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    search!(Entity => GuildId eq data_id.as_str())
        .filter(clearable(user_id))
        .count(db)
        .await
}

/// Clears them and says how many there were.
pub async fn clear(
    db: &ADb,
    guild_id: &str,
    user_id: Option<&str>,
    by: &Person,
) -> Result<u64, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let ids: Vec<String> = search!(Entity => GuildId eq data_id.as_str())
        .filter(clearable(user_id))
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let mut cleared = 0;
    for ids in ids.chunks(AT_ONCE) {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        cleared += delete(db, by, &data_id, &ids).await?;
    }
    Ok(cleared)
}
