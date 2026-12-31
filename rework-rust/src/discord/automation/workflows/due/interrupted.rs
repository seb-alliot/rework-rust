//! The runs cut by a stop of the bot. They are closed, not started again: some of their
//! actions may be done, and would give a role or coins twice.
// Bot: workflowService.ts, `closeInterruptedExecutions`.
use runique::{prelude::*, sea_orm::Condition};

use super::served_among;
use crate::launching::recorded::{self, RUNNING};
use base_database::db::now;
use entities_automations::workflow_execution::{Column, Entity};

const INTERRUPTED: &str = "Interrompue : le bot s'est arrêté pendant l'exécution. Les étapes déjà faites ne sont pas rejouées.";
/// The others wait for the next minute.
const MOST_AT_ONCE: u64 = 50;

/// Closes those whose lease is over, or that never had one: an older version wrote them, and
/// was restarted since.
pub(super) async fn close(engine: &AEngine) -> Result<(), DbErr> {
    let db = &engine.db;
    let now = now();
    let left = || {
        let is_over = Condition::any()
            .add(Column::ResumeAt.is_null())
            .add(Column::ResumeAt.lte(now));
        Condition::all()
            .add(Column::Status.eq(RUNNING))
            .add(is_over)
    };
    let guild_ids = Entity::find()
        .select_only()
        .column(Column::GuildId)
        .distinct()
        .filter(left())
        .into_tuple::<String>()
        .all(db)
        .await?;
    let served = served_among(guild_ids).await;
    if served.is_empty() {
        return Ok(());
    }
    let stale = search!(Entity => GuildId in (served))
        .filter(left())
        .limit(MOST_AT_ONCE)
        .all(db)
        .await?;
    for execution in stale {
        if let Err(error) = recorded::fail(engine, &execution, INTERRUPTED).await {
            let execution_id = execution.id.as_str();
            tracing::error!(%error, execution_id, "automatisation interrompue non close");
        }
    }
    Ok(())
}
