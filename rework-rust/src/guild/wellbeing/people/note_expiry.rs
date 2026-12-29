//! The last day of the notes already written, when the owner keeps them for less time.
use runique::chrono::{Months, TimeDelta};
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, QueryTrait};
use sea_query::CaseStatement;

use super::profile_changes::SHORT_MONTHS;
use base_database::db::now;
use base_web::response::Failure;
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};

/// The cell is told this many days before a note goes.
const NOTICE_DAYS: i64 = 7;
/// A database takes so many values in a statement and no more.
const NOTES_AT_ONCE: usize = 1_000;

type Row = (
    String,
    NaiveDateTime,
    Option<NaiveDateTime>,
    NaiveDateTime,
    bool,
);

/// Brings the notes of the server back to `months` from the day they were written or
/// last prolonged, never sooner than the notice. Says how many moved: they are announced
/// again.
// Bot: wellbeingProfilePolicy.ts, `shortenedExpiry`.
pub async fn shorten(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    months: i32,
) -> Result<usize, Failure> {
    let soonest = now() + TimeDelta::days(NOTICE_DAYS);
    let of_server = profile::Entity::find()
        .select_only()
        .column(profile::Column::Id)
        .filter(profile::Column::GuildId.eq(guild_id))
        .into_query();
    // One that goes sooner than the notice doesn't move.
    let notes: Vec<Row> = note::Entity::find()
        .select_only()
        .columns([
            note::Column::Id,
            note::Column::CreatedAt,
            note::Column::ExtendedAt,
            note::Column::ExpiresAt,
            note::Column::Sensitive,
        ])
        .filter(note::Column::ProfileId.in_subquery(of_server))
        .filter(note::Column::ExpiresAt.gt(soonest))
        .into_tuple()
        .all(transaction)
        .await?;
    let moved: Vec<(String, NaiveDateTime)> = notes
        .into_iter()
        .filter_map(|(id, created_at, extended_at, expires_at, sensitive)| {
            let months = if sensitive {
                Ord::min(months, SHORT_MONTHS)
            } else {
                months
            };
            let from = extended_at.unwrap_or(created_at);
            let last_day = from.checked_add_months(Months::new(months.unsigned_abs()))?;
            let last_day = Ord::max(last_day, soonest);
            (last_day < expires_at).then_some((id, last_day))
        })
        .collect();

    for some in moved.chunks(NOTES_AT_ONCE) {
        let ids = some.iter().map(|(id, _)| id.as_str());
        let days = some
            .iter()
            .fold(CaseStatement::new(), |days, (id, last_day)| {
                days.case(note::Column::Id.eq(id.as_str()), Expr::value(*last_day))
            })
            .finally(Expr::col(note::Column::ExpiresAt));
        note::Entity::update_many()
            .col_expr(note::Column::ExpiresAt, days.into())
            .col_expr(
                note::Column::PurgeWarnedAt,
                Expr::value(None::<NaiveDateTime>),
            )
            .filter(note::Column::Id.is_in(ids))
            .exec(transaction)
            .await?;
    }
    Ok(moved.len())
}
