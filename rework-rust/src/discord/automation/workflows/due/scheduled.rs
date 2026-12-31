//! The automations on a schedule, looked at every minute on the clock of their server.
// Bot: workflowService.ts, `dispatchScheduledWorkflows`.
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::Condition,
};

use super::{
    is_running,
    server_clock::{minute_of, minutes_to_sweep, wall_minute, zones},
};
use crate::launching;
use base_database::db::now;
use base_scheduling::{cron::falls_on, time_zones::zone_of};
use base_writing::format::iso_date;
use discord_shared::checks::failures::Failed;
use entities_automations::workflow::{ActiveModel, Column, Entity, Model};
use guild_workflows::graph::Graph;

const EVENT: &str = "schedule:fired";

pub async fn start(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let minute = minute_of(now());
    // Before anything else: a minute without anything to start is seen all the same.
    let minutes = minutes_to_sweep(minute);

    let workflows = search!(Entity => Enabled eq true, TriggerEvent eq EVENT)
        .all(db)
        .await?;
    let waiting: Vec<(Model, String)> = workflows
        .into_iter()
        .filter(|workflow| workflow.last_run_at.is_none_or(|last| last < minute))
        .filter_map(|workflow| {
            let times = times_of(&workflow)?;
            Some((workflow, times))
        })
        .collect();
    if waiting.is_empty() {
        return Ok(());
    }
    let guild_ids: Vec<&str> = waiting
        .iter()
        .map(|(workflow, _)| workflow.guild_id.as_str())
        .collect();
    let zones = zones(db, &guild_ids).await?;

    for (workflow, times) in &waiting {
        let zone = zones.get(&workflow.guild_id).copied();
        let zone = zone.unwrap_or_else(|| zone_of(None));
        // Started once at the most, for the latest of the minutes it falls on.
        let mut fallen = minutes.iter().copied();
        let Some(fired_at) = fallen.find(|minute| falls_on(times, *minute, zone)) else {
            continue;
        };
        // The night the clocks go back, « every day at 02:30 » comes twice.
        let is_same_minute =
            |last: NaiveDateTime| wall_minute(last, zone) == wall_minute(fired_at, zone);
        if workflow.last_run_at.is_some_and(is_same_minute) {
            continue;
        }
        if let Err(error) = start_one(engine, workflow, times, fired_at).await {
            let workflow_id = workflow.id.as_str();
            tracing::error!(%error, workflow_id, "automatisation planifiée non lancée");
        }
    }
    Ok(())
}

/// The cron expression of its trigger, when it has one.
fn times_of(workflow: &Model) -> Option<String> {
    let graph = Graph::of(&workflow.graph)?;
    let mut nodes = graph.nodes.iter();
    let trigger = nodes.find(|node| node.kind == "OnSchedule")?;
    let times = trigger.setting("cron").as_str()?.trim();
    (!times.is_empty()).then(|| times.to_string())
}

async fn start_one(
    engine: &AEngine,
    workflow: &Model,
    times: &str,
    fired_at: NaiveDateTime,
) -> Result<(), DbErr> {
    let here = workflow.guild_id.as_str();
    if !is_running(engine, here).await? || !reserve(&engine.db, workflow, fired_at).await? {
        return Ok(());
    }
    let payload = json!({ "firedAt": iso_date(&fired_at), "cron": times });
    launching::run_one(engine, here, workflow, payload).await;
    Ok(())
}

/// Whether the minute is ours: of two passes that read before either writes, the database
/// lets one through. The minute itself is written, not the time it is now: a slow automation
/// before this one would shift what [`wall_minute`] compares.
async fn reserve(db: &ADb, workflow: &Model, fired_at: NaiveDateTime) -> Result<bool, DbErr> {
    let is_free = Condition::any()
        .add(Column::LastRunAt.is_null())
        .add(Column::LastRunAt.lt(fired_at));
    let reserved = Entity::update_many()
        .set(ActiveModel {
            last_run_at: Set(Some(fired_at)),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::Id.eq(workflow.id.as_str()))
        .filter(is_free)
        .exec(db)
        .await?;
    Ok(reserved.rows_affected > 0)
}
