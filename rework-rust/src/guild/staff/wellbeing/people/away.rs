//! Whether someone who follows a case is away: its page says so, and their reminders go to
//! who stands in for them.
use runique::{prelude::*, sea_orm::Condition};

use base_database::db::now;
use entities_team::{
    staff_absence::{self as absence, AbsenceStatus},
    staff_member as staff,
};
use guild_core::network::data_server;

/// The absence under way of the member `user_id`; one only asked for doesn't count.
// Bot: wellbeingAbsence.ts, `currentAbsence`.
pub async fn away_now(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<absence::Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let now = now();
    let not_over = Condition::any()
        .add(absence::Column::IsIndefinite.eq(true))
        .add(absence::Column::EndDate.is_null())
        .add(absence::Column::EndDate.gt(now));
    let found = search!(absence::Entity =>
        GuildId eq data_id,
        Status in ([AbsenceStatus::Approved, AbsenceStatus::Acknowledged]),
        IsVoid eq false,
        EndedAt isnull,
        StartDate lte now)
    .into_select()
    .filter(not_over)
    .find_also_related(staff::Entity)
    .filter(staff::Column::UserId.eq(user_id))
    .one(db)
    .await?;
    Ok(found.map(|(absence, _)| absence))
}
