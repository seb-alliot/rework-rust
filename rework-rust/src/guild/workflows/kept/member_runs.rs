//! How many times an automation ran for a member today, and this hour.
use runique::chrono_tz::Tz;
use runique::{aliases::ADb, prelude::*};
use sea_query::{CaseStatement, ExprTrait, OnConflict};

use base_database::db::now;
use entities_automations::workflow_member_run::{ActiveModel, Column, Entity};

/// Counts this run, and gives how many there were today then this hour, this one included.
/// The day is the one the members of the server live in, in `zone`.
pub async fn count(
    db: &ADb,
    workflow_id: &str,
    zone: Tz,
    user_id: &str,
) -> Result<(i64, i64), DbErr> {
    let here = Utc::now().with_timezone(&zone);
    let day = here.format("%Y-%m-%d").to_string();
    let hour = here.format("%Y-%m-%dT%H").to_string();
    tokio::try_join!(
        count_in(db, workflow_id, user_id, "day", day),
        count_in(db, workflow_id, user_id, "hour", hour),
    )
}

/// One row by period, which starts again at one when another day or hour comes. In one
/// statement: two messages of a member at the same moment both count.
async fn count_in(
    db: &ADb,
    workflow_id: &str,
    user_id: &str,
    period: &str,
    key: String,
) -> Result<i64, DbErr> {
    let counted = CaseStatement::new()
        .case(
            Expr::col((Entity, Column::PeriodKey)).eq(key.as_str()),
            Expr::col((Entity, Column::Count)).add(1),
        )
        .finally(1);
    let row = Entity::insert(ActiveModel {
        workflow_id: Set(workflow_id.to_string()),
        user_id: Set(user_id.to_string()),
        period: Set(period.to_string()),
        period_key: Set(key),
        count: Set(1),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::WorkflowId, Column::UserId, Column::Period])
            .value(Column::Count, counted)
            .update_columns([Column::PeriodKey, Column::UpdatedAt])
            .to_owned(),
    )
    .exec_with_returning(db)
    .await?;
    Ok(i64::from(row.count))
}
