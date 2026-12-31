//! The cooldowns under way.
use runique::chrono::TimeDelta;
use runique::sea_orm::TryInsertResult;
use runique::{aliases::ADb, prelude::*};

use base_database::db::now;
use entities_automations::workflow_cooldown::{ActiveModel, Column, Entity};

/// Whether `subject` may pass: its cooldown then starts again, for `seconds`. Only one of
/// two runs at the same moment does.
pub async fn claim(
    db: &ADb,
    workflow_id: &str,
    node_id: &str,
    subject: &str,
    seconds: i64,
) -> Result<bool, DbErr> {
    let now = now();
    let until = now + TimeDelta::seconds(seconds);
    let started_again = Entity::update_many()
        .set(ActiveModel {
            until: Set(until),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::WorkflowId.eq(workflow_id))
        .filter(Column::NodeId.eq(node_id))
        .filter(Column::SubjectKey.eq(subject))
        .filter(Column::Until.lte(now))
        .exec(db)
        .await?;
    if started_again.rows_affected > 0 {
        return Ok(true);
    }
    let first = Entity::insert(ActiveModel {
        workflow_id: Set(workflow_id.to_string()),
        node_id: Set(node_id.to_string()),
        subject_key: Set(subject.to_string()),
        until: Set(until),
    })
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    Ok(matches!(first, TryInsertResult::Inserted(added) if added > 0))
}

/// Erases those over for a day, which hold nobody back, and says how many.
pub async fn erase_old(db: &ADb) -> Result<u64, DbErr> {
    let erased = Entity::delete_many()
        .filter(Column::Until.lt(now() - TimeDelta::days(1)))
        .exec(db)
        .await?;
    Ok(erased.rows_affected)
}
