//! The calls of the planning that start: who takes part is told once.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::now as this_instant;
use entities_team::{
    staff_call::{self as call, CallStatus},
    staff_call_invitee as invitee, staff_member as staff,
};

/// A call created or moved further in the past isn't announced any more.
const ANNOUNCED_FOR: TimeDelta = TimeDelta::minutes(10);

/// Those of all the servers.
pub async fn starting(db: &ADb, now: NaiveDateTime) -> Result<Vec<call::Model>, DbErr> {
    let since = now - ANNOUNCED_FOR;
    search!(
        call::Entity =>
        Status in [CallStatus::Scheduled, CallStatus::Active],
        StartNotifiedAt isnull,
        ScheduledAt lte now,
        ScheduledAt gt since
    )
    .all(db)
    .await
}

/// The Discord accounts of who created the call and of who is invited to it.
pub async fn people(db: &ADb, call: &call::Model) -> Result<Vec<String>, DbErr> {
    let mut staff_ids: Vec<String> = search!(invitee::Entity => CallId eq call.id.as_str())
        .into_select()
        .select_only()
        .column(invitee::Column::StaffUserId)
        .into_tuple()
        .all(db)
        .await?;
    staff_ids.push(call.creator_id.clone());
    search!(staff::Entity => Id in (staff_ids))
        .into_select()
        .select_only()
        .column(staff::Column::UserId)
        .into_tuple()
        .all(db)
        .await
}

/// `false` when it was announced meanwhile.
pub async fn claim(db: &ADb, call: &call::Model, now: NaiveDateTime) -> Result<bool, DbErr> {
    let claimed = call::Entity::update_many()
        .set(call::ActiveModel {
            start_notified_at: Set(Some(now)),
            updated_at: Set(this_instant()),
            ..Default::default()
        })
        .filter(call::Column::Id.eq(call.id.as_str()))
        .filter(call::Column::StartNotifiedAt.is_null())
        .exec(db)
        .await?;
    Ok(claimed.rows_affected > 0)
}
