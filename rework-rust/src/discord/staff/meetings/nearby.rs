//! The meeting a member speaks of without naming it: the nearest one.
use runique::{chrono::TimeDelta, prelude::*};

use base_database::db::now;
use entities_team::{staff_meeting as meeting, staff_meeting::MeetingStatus};
use guild_core::network::data_server;

/// The meeting still planned whose start is the nearest, no longer past than `since` and no
/// further than `within`.
pub async fn nearest(
    db: &ADb,
    guild_id: &str,
    since: TimeDelta,
    within: TimeDelta,
) -> Result<Option<meeting::Model>, DbErr> {
    let now = now();
    let data_id = data_server(db, guild_id).await;
    let planned = search!(meeting::Entity =>
        GuildId eq data_id, Status eq MeetingStatus::Scheduled,
        ScheduledAt gt now - since, ScheduledAt lt now + within)
    .all(db)
    .await?;
    let distance = |planned: &meeting::Model| (planned.scheduled_at - now).abs();
    Ok(planned.into_iter().min_by_key(distance))
}
