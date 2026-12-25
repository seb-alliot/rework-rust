//! The absences and the meetings of the staff.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::{Queue, Waiting, first_of};
use crate::tasks::{LONGEST_TITLE, Preview, Severity, Subject, first_filled, shortened};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_meeting as meeting,
    staff_meeting::MeetingStatus, staff_member,
};
use sea_query::Order;

const MEETINGS_AHEAD_DAYS: i64 = 2;

const MEETING_SOON_HOURS: i64 = 2;

pub(super) async fn absences(db: &ADb, data_id: &str) -> Queue {
    use absence::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(AbsenceStatus::Pending))
        .filter(Column::IsVoid.eq(false));
    let found: Waiting<(String, String, NaiveDateTime, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::StaffUserId,
            Column::StartDate,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let staff_ids = found.first.iter().map(|row| row.1.as_str());
    let names = staff_names(db, staff_ids.collect()).await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::AbsencesPending,
        Severity::Warning,
        "/planning/absence",
        oldest,
        |(id, staff_id, starts_at, _)| {
            let name = names.get(&staff_id).cloned().unwrap_or_default();
            Preview::new(id, name, Some(&starts_at))
        },
    ))
}

/// The names of the lines `staff_ids` of the staff, by identifier.
async fn staff_names(db: &ADb, staff_ids: Vec<&str>) -> Result<HashMap<String, String>, DbErr> {
    use staff_member::{Column, Entity};
    if staff_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let staff: Vec<(String, Option<String>, Option<String>, String)> = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::DisplayName,
            Column::Username,
            Column::UserId,
        ])
        .filter(Column::Id.is_in(staff_ids))
        .into_tuple()
        .all(db)
        .await?;
    Ok(staff
        .into_iter()
        .map(|(id, display_name, username, user_id)| {
            let name = first_filled(&[display_name.as_deref(), username.as_deref()])
                .unwrap_or(&user_id)
                .to_string();
            (id, name)
        })
        .collect())
}

/// The meetings to come: something due, not something that waits.
pub(super) async fn meetings(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use meeting::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(MeetingStatus::Scheduled))
        .filter(Column::ScheduledAt.gte(now))
        .filter(Column::ScheduledAt.lte(now + TimeDelta::days(MEETINGS_AHEAD_DAYS)));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::Title, Column::ScheduledAt],
        (Column::ScheduledAt, Order::Asc),
    )
    .await?;
    let is_soon = found
        .first
        .iter()
        .any(|row| row.2 - now < TimeDelta::hours(MEETING_SOON_HOURS));
    Ok(found.task(
        Subject::MeetingsUpcoming,
        if is_soon {
            Severity::Warning
        } else {
            Severity::Info
        },
        "/planning/meeting",
        None,
        |(id, title, at)| Preview::new(id, shortened(&title, LONGEST_TITLE), Some(&at)),
    ))
}
