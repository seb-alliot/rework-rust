//! The reminders whose time has come. Each is kept for one pass before it is sent, by the
//! same write as the TypeScript bot (`reminderService.ts`): only one of the two gets it.
use runique::prelude::*;

use super::repeat::{Repeat, zone_on};
use base_database::db::now as this_instant;
use entities_team::staff_reminder as reminder;

/// Those of all the servers, the oldest first.
pub async fn due(db: &ADb, now: NaiveDateTime) -> Result<Vec<reminder::Model>, DbErr> {
    search!(reminder::Entity => Fired eq false, TargetTime lte now, asc TargetTime)
        .all(db)
        .await
}

/// `false` when another pass has it, or when it was removed or moved meanwhile. A repeated
/// reminder never counts as sent: keeping it is moving it to its next time.
pub async fn claim(
    db: &ADb,
    reminder: &reminder::Model,
    now: NaiveDateTime,
) -> Result<bool, DbErr> {
    let next = match reminder.repeat.as_deref().and_then(Repeat::named) {
        Some(repeat) => {
            let zone = zone_on(db, &reminder.guild_id).await?;
            let first = reminder.repeat_from.unwrap_or(reminder.target_time);
            repeat.next_after(first, zone, now)
        }
        None => None,
    };
    let kept = match next {
        Some(next) => reminder::ActiveModel {
            target_time: Set(next),
            updated_at: Set(this_instant()),
            ..Default::default()
        },
        None => reminder::ActiveModel {
            fired: Set(true),
            updated_at: Set(this_instant()),
            ..Default::default()
        },
    };
    let claimed = reminder::Entity::update_many()
        .set(kept)
        .filter(reminder::Column::Id.eq(reminder.id.as_str()))
        .filter(reminder::Column::Fired.eq(false))
        .filter(reminder::Column::TargetTime.eq(reminder.target_time))
        .exec(db)
        .await?;
    Ok(claimed.rows_affected > 0)
}

/// Makes it due again, as it was before [`claim`].
pub async fn release(db: &ADb, reminder: &reminder::Model) -> Result<(), DbErr> {
    reminder::Entity::update_many()
        .set(reminder::ActiveModel {
            target_time: Set(reminder.target_time),
            fired: Set(false),
            updated_at: Set(this_instant()),
            ..Default::default()
        })
        .filter(reminder::Column::Id.eq(reminder.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}
