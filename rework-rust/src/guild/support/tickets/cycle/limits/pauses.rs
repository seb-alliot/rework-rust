//! What the bot does by itself in a ticket, put on hold: reminders, objectives, closings.
// Bot: ticketCloseRequestService.ts, `pauseTicket`, `resumeTicket`, `notPausedWhere`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use base_database::db::now;
use entities_support::ticket::{ActiveModel, Column, Entity, Model};

/// How long a pause lasts, in hours, under the names `/ticket pause` offers; `None` until
/// somebody ends it.
const LENGTHS: [(&str, Option<i64>); 8] = [
    ("1h", Some(1)),
    ("6h", Some(6)),
    ("12h", Some(12)),
    ("1d", Some(24)),
    ("3d", Some(3 * 24)),
    ("1w", Some(7 * 24)),
    ("30d", Some(30 * 24)),
    ("indefinite", None),
];

/// Holds the ticket for as long as `lasts` names; gives when it ends, `None` without an end.
/// Discord only offers the names of the list: another one is a mistake of who calls.
pub async fn pause(
    db: &ADb,
    ticket_id: &str,
    lasts: &str,
    actor_id: &str,
) -> Result<Option<NaiveDateTime>, DbErr> {
    let Some((_, hours)) = LENGTHS.iter().find(|(name, _)| *name == lasts) else {
        return Err(DbErr::Custom(format!("durée de pause inconnue : {lasts}")));
    };
    let until = hours.map(|hours| now() + TimeDelta::hours(hours));
    let paused = ActiveModel {
        paused: Set(true),
        paused_until: Set(until),
        paused_by_id: Set(Some(actor_id.to_string())),
        ..<ActiveModel as Default>::default()
    };
    write(db, ticket_id, paused).await?;
    Ok(until)
}

/// Ends the pause. The reminder of inactivity starts over: after a long pause, the ticket
/// would close at once.
pub async fn resume(db: &ADb, ticket_id: &str) -> Result<(), DbErr> {
    let resumed = ActiveModel {
        paused: Set(false),
        paused_until: Set(None),
        paused_by_id: Set(None),
        inactivity_alert_sent: Set(false),
        ..<ActiveModel as Default>::default()
    };
    write(db, ticket_id, resumed).await
}

async fn write(db: &ADb, ticket_id: &str, mut changes: ActiveModel) -> Result<(), DbErr> {
    changes.updated_at = Set(now());
    Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(ticket_id))
        .exec(db)
        .await?;
    Ok(())
}

pub fn is_paused(ticket: &Model) -> bool {
    ticket.paused && ticket.paused_until.is_none_or(|until| until > now())
}

/// The tickets that aren't on hold: never paused, or no longer.
pub fn not_paused() -> Condition {
    Condition::any()
        .add(Column::Paused.eq(false))
        .add(Column::PausedUntil.lt(now()))
}
