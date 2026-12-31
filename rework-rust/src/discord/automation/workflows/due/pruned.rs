//! The journal of the runs, erased at night: it holds what started each of them, messages
//! included. The counters of the automations stay.
// Bot: workflowService.ts, `pruneWorkflowExecutions`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::QueryTrait};

use base_database::db::now;
use discord_shared::checks::failures::Failed;
use entities_automations::{
    workflow,
    workflow_execution::{Column, Entity},
};
use guild_workflows::kept::cooldowns;

const KEPT_DAYS: i64 = 30;
/// By automation: one started by each message of a busy server would keep hundreds of
/// thousands.
const MOST_KEPT: u64 = 1000;
/// The others still have to go on.
const FINISHED: [&str; 3] = ["COMPLETED", "FAILED", "CANCELLED"];
/// Erased at once: more would hold the table.
const BATCH: u64 = 2000;

/// For all the servers, whoever serves them.
pub async fn erase(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let too_old = now() - TimeDelta::days(KEPT_DAYS);
    let workflow_ids = workflow::Entity::find()
        .select_only()
        .column(workflow::Column::Id)
        .into_tuple::<String>()
        .all(db)
        .await?;
    let mut erased = 0;
    for workflow_id in &workflow_ids {
        erased += erase_those_of(db, workflow_id, too_old).await?;
    }
    if erased > 0 {
        tracing::info!(erased, "exécutions d'automatisations purgées");
    }
    cooldowns::erase_old(db).await?;
    Ok(())
}

/// Erases those from before `too_old`, or past the most kept; how many. Their steps go with
/// them.
async fn erase_those_of(db: &ADb, workflow_id: &str, too_old: NaiveDateTime) -> Result<u64, DbErr> {
    let oldest_kept: Option<NaiveDateTime> =
        search!(Entity => WorkflowId eq workflow_id, Status in (FINISHED), desc StartedAt)
            .offset(MOST_KEPT - 1)
            .limit(1)
            .into_select()
            .select_only()
            .column(Column::StartedAt)
            .into_tuple()
            .one(db)
            .await?;
    let before = oldest_kept.map_or(too_old, |oldest_kept| Ord::max(oldest_kept, too_old));
    let mut erased = 0;
    loop {
        let batch = search!(
            Entity => WorkflowId eq workflow_id, Status in (FINISHED), StartedAt lt before
        )
        .limit(BATCH)
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_query();
        let gone = Entity::delete_many()
            .filter(Column::Id.in_subquery(batch))
            .exec(db)
            .await?
            .rows_affected;
        erased += gone;
        if gone < BATCH {
            return Ok(erased);
        }
    }
}
