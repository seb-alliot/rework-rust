//! What the cell no longer keeps: the cases closed for a year or left in the bin a month,
//! the messages that worried it after a month, and each note on its last day. A case or a
//! note goes a week after it was announced, never before.
// Bot: wellbeingRetention.ts, wellbeingRetentionPolicy.ts.
use base_database::db::now;
use discord_shared::checks::failures::Failed;
use entities_support::{
    wellbeing_case as case, wellbeing_distress_signal as signal, wellbeing_profile as profile,
    wellbeing_profile_note as note,
};
use runique::{chrono::TimeDelta, prelude::*, sea_orm::QueryTrait};

/// How long a closed case is kept after its last change.
pub const CLOSED_FOR: TimeDelta = TimeDelta::days(365);
/// How long before it goes the cell is told.
pub const NOTICE: TimeDelta = TimeDelta::days(7);
const IN_BIN_FOR: TimeDelta = TimeDelta::days(30);
const SIGNALS_FOR: TimeDelta = TimeDelta::days(30);

/// Whether the end of a case was announced since its last change: opened again then closed
/// again, it is announced again.
pub fn is_announced() -> Expr {
    use runique::sea_orm::ExprTrait;

    Expr::col(case::Column::PurgeWarnedAt).gt(Expr::col(case::Column::UpdatedAt))
}

pub async fn erase_expired(engine: &AEngine) -> Result<(), Failed> {
    let (db, now) = (&engine.db, now());
    let closed = case::Entity::delete_many()
        .filter(case::Column::Status.eq("CLOSED"))
        .filter(case::Column::DeletedAt.is_null())
        .filter(case::Column::UpdatedAt.lt(now - CLOSED_FOR))
        .filter(case::Column::PurgeWarnedAt.lte(now - NOTICE))
        .filter(is_announced())
        .exec(db)
        .await?;
    let in_bin = case::Entity::delete_many()
        .filter(case::Column::DeletedAt.lt(now - IN_BIN_FOR))
        .exec(db)
        .await?;
    signal::Entity::delete_many()
        .filter(signal::Column::CreatedAt.lt(now - SIGNALS_FOR))
        .exec(db)
        .await?;
    let notes = note::Entity::delete_many()
        .filter(note::Column::ExpiresAt.lte(now))
        .filter(note::Column::PurgeWarnedAt.lte(now - NOTICE))
        .exec(db)
        .await?;
    // Not one just made: its first note may be on its way.
    let with_notes = note::Entity::find()
        .select_only()
        .column(note::Column::ProfileId)
        .into_query();
    profile::Entity::delete_many()
        .filter(profile::Column::Id.not_in_subquery(with_notes))
        .filter(profile::Column::UpdatedAt.lt(now - TimeDelta::days(1)))
        .exec(db)
        .await?;
    tracing::info!(
        closed = closed.rows_affected,
        in_bin = in_bin.rows_affected,
        notes = notes.rows_affected,
        "conservation de la cellule appliquée"
    );
    Ok(())
}
