//! The runs whose wait is over, looked at every minute: unlike a timer, it outlives a restart.
// Bot: workflowService.ts, `resumePendingExecutions`.
use runique::prelude::{serde_json::json, *};
use sea_query::{Func, extension::postgres::PgExpr};

use super::{interrupted, is_running};
use crate::{
    effects::{Around, Live, Refused},
    launching::recorded::{self, RUNNING, Recorded, WAITING, lease_end},
};
use base_bot::told::cascade;
use base_database::db::now;
use base_discord::server_content::server::{self, Server};
use discord_shared::checks::failures::Failed;
use entities_automations::{
    workflow,
    workflow_execution::{ActiveModel, Column, Entity, Model},
};
use guild_workflows::{
    engine::{self, Start},
    graph::Graph,
    state::State,
};

/// The longest overdue first; the others wait for the next minute.
const MOST_AT_ONCE: u64 = 50;
const TURNED_OFF: &str = "Workflow désactivé pendant l'attente.";

pub async fn resume(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    interrupted::close(engine).await?;

    let now = now();
    let homes = search!(Entity => Status eq WAITING, ResumeAt lte now)
        .into_select()
        .select_only()
        .expr(home())
        .distinct()
        .into_tuple::<String>()
        .all(db)
        .await?;
    let mut running = Vec::with_capacity(homes.len());
    for guild_id in homes {
        // Left waiting where the automations are off, out of the way of the others.
        if is_running(engine, &guild_id).await? {
            running.push(guild_id);
        }
    }
    if running.is_empty() {
        return Ok(());
    }

    let due = search!(Entity => Status eq WAITING, ResumeAt lte now, asc ResumeAt)
        .filter(is_from(running))
        .limit(MOST_AT_ONCE)
        .into_select()
        .find_also_related(workflow::Entity)
        .all(db)
        .await?;
    for (execution, workflow) in due {
        let Some(workflow) = workflow else {
            continue;
        };
        if let Err(error) = take_up(engine, &execution, &workflow).await {
            let execution_id = execution.id.as_str();
            tracing::error!(%error, execution_id, "reprise d'une automatisation en échec");
        }
    }
    Ok(())
}

/// The server a run started on. The row is kept under the main server of a network, and only
/// its state says which one it was; an older one doesn't.
fn home() -> Expr {
    let started_on = Expr::col((Entity, Column::Context)).cast_json_field("originServer");
    Func::coalesce([started_on, Expr::col((Entity, Column::GuildId))]).into()
}

fn is_from(guild_ids: Vec<String>) -> Expr {
    use sea_query::ExprTrait;

    home().is_in(guild_ids)
}

/// The same as [`home`], for a row read.
fn home_of(execution: &Model) -> &str {
    let context = execution.context.as_ref();
    let started_on = context.and_then(|context| context["originServer"].as_str());
    started_on.unwrap_or(&execution.guild_id)
}

/// Goes on with a run, once it is reserved: another bot may see the same server.
async fn take_up(
    engine: &AEngine,
    execution: &Model,
    workflow: &workflow::Model,
) -> Result<(), DbErr> {
    let here = home_of(execution);
    // Discord out of reach, the run waits: it isn't lost.
    let Ok(server) = server::server(here).await else {
        return Ok(());
    };
    let Some(server) = &*server else {
        return Ok(());
    };
    if !workflow.enabled {
        let cancelled = ActiveModel {
            status: Set("CANCELLED".to_string()),
            completed_at: Set(Some(now())),
            error: Set(Some(TURNED_OFF.to_string())),
            ..<ActiveModel as Default>::default()
        };
        change_waiting(&engine.db, execution, cancelled).await?;
        return Ok(());
    }
    let reserved = ActiveModel {
        status: Set(RUNNING.to_string()),
        resume_at: Set(Some(lease_end())),
        ..<ActiveModel as Default>::default()
    };
    let Some(execution) = change_waiting(&engine.db, execution, reserved).await? else {
        return Ok(());
    };
    if let Err(why) = go_on(engine, here, server, &execution, workflow).await {
        let execution_id = execution.id.as_str();
        tracing::error!(%why, execution_id, "automatisation reprise en échec");
        recorded::fail(engine, &execution, &why.0).await?;
    }
    Ok(())
}

/// The row as changed, `None` when it no longer waited.
async fn change_waiting(
    db: &ADb,
    execution: &Model,
    change: ActiveModel,
) -> Result<Option<Model>, DbErr> {
    let changed = Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(execution.id.as_str()))
        .filter(Column::Status.eq(WAITING))
        .exec_with_returning(db)
        .await?;
    Ok(changed.into_iter().next())
}

async fn go_on(
    engine: &AEngine,
    here: &str,
    server: &Server,
    execution: &Model,
    workflow: &workflow::Model,
) -> Result<(), Refused> {
    let kept = execution.context.as_ref();
    let kept = kept.ok_or_else(|| Refused("État de l'exécution absent.".to_string()))?;
    let state = State::deserialize(kept).map_err(|error| Refused(error.to_string()))?;
    let graph = Graph::of(&workflow.graph);
    let graph = graph.ok_or_else(|| Refused("Graphe illisible.".to_string()))?;
    // Without its depth, an older run is placed inside an automation: it may still start
    // others, but not from zero.
    let depth = state.cascade_depth.unwrap_or(1);
    let live = Live {
        around: Around {
            engine,
            here,
            data_id: &execution.guild_id,
            workflow_id: &workflow.id,
            server,
        },
    };
    let run = engine::run(&graph, &live, Start::Resumed(state));
    let mut finished = cascade::at(depth, run).await;
    // It may wait again.
    finished.state.cascade_depth = Some(depth);
    finished.state.origin_server = Some(here.to_string());

    let nothing = json!({});
    let run = Recorded {
        here,
        data_id: &execution.guild_id,
        workflow_id: &workflow.id,
        payload: execution.trigger_payload.as_ref().unwrap_or(&nothing),
        execution_id: Some(&execution.id),
        is_resumed: true,
    };
    recorded::save(engine, run, &finished).await?;
    Ok(())
}
