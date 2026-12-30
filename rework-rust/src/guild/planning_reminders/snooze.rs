//! Putting off a reminder already sent, by the buttons under it.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::{create_or_change, now as this_instant};
use entities_team::staff_reminder as reminder;

/// The delays offered, in minutes.
pub const DELAYS: [i64; 3] = [10, 60, 24 * 60];

/// What the identifier of the copy of a repeated reminder ends with.
pub(super) const COPY: &str = "-snooze";

/// Gives the new time, or `None` for a reminder removed or somebody else's. A second click
/// moves the same one instead of adding another: a plain reminder waits again, a repeated
/// one keeps its rhythm and leaves this to a single copy.
pub async fn snooze(
    db: &ADb,
    id: &str,
    user_id: &str,
    minutes: i64,
    now: NaiveDateTime,
) -> Result<Option<NaiveDateTime>, DbErr> {
    if !DELAYS.contains(&minutes) {
        return Ok(None);
    }
    let found = search!(reminder::Entity => Id eq id, UserId eq user_id)
        .first(db)
        .await?;
    let Some(found) = found else {
        return Ok(None);
    };
    let until = now + TimeDelta::minutes(minutes);
    if found.repeat.as_deref().is_none_or(str::is_empty) {
        let moved = reminder::Entity::update_many()
            .set(reminder::ActiveModel {
                target_time: Set(until),
                fired: Set(false),
                updated_at: Set(this_instant()),
                ..Default::default()
            })
            .filter(reminder::Column::Id.eq(id))
            .exec(db)
            .await?;
        return Ok((moved.rows_affected > 0).then_some(until));
    }
    let copy = reminder::ActiveModel {
        id: Set(format!("{id}{COPY}")),
        guild_id: Set(found.guild_id),
        user_id: Set(found.user_id),
        channel_id: Set(found.channel_id),
        message: Set(found.message),
        task_id: Set(found.task_id),
        call_id: Set(found.call_id),
        meeting_id: Set(found.meeting_id),
        target_time: Set(until),
        fired: Set(false),
        ..Default::default()
    };
    Box::pin(create_or_change(db, copy, &[reminder::Column::Id])).await?;
    Ok(Some(until))
}
