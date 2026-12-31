//! Starts the automations an event concerns, and writes down what became of them. Never from
//! a listener itself: a run may last fifteen seconds, and has its own places.
//!
//! What an event carries has the names of `KotboEventMap`
//! (`packages/core/src/eventBus.types.ts`). Those made from `member:update` add `roleId`, and
//! `voice:move` adds `channelId`, the channel the member arrives in.
// Bot: workflowService.ts, `dispatchEvent` and `runAndPersist`.
mod active_events;
mod alert;
mod as_it_is_now;
mod first_action;
mod matching;
mod places;
pub mod recorded;

use entities_automations::workflow;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    tokio::task::JoinHandle,
};

use crate::{
    WORKFLOWS,
    effects::{Around, Live},
    reading, triggers,
};
use base_bot::told::cascade;
use base_database::data_server::data_server;
use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, server::servers};
use first_action::Followed;
use guild_workflows::{
    effects::Outputs,
    engine::{self, Start},
    graph::Graph,
    kept::member_runs,
    state::{Outcome, RUN_INFO, State},
};
use recorded::Recorded;

pub(crate) use places::start;

/// How many automations may start one another. An action has effects of its own, which may
/// start the same automation again: « when a sanction is given, kick the member » would never
/// end.
const MOST_IN_A_ROW: u32 = 3;

/// What became of one automation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Completed,
    /// It waits, and goes on later.
    Suspended,
    /// What happened didn't concern it: a member who left meanwhile.
    Skipped,
    Failed,
}

/// Runs all the automations of `here` that `event` starts, and waits for them. None where
/// the module is off, or past three automations in a row; one failure when they can't even be
/// looked for, for who waits to say so. They go on when who waits leaves.
pub async fn dispatch(engine: &AEngine, here: &str, event: &str, payload: Value) -> Vec<Run> {
    let under_way = match start_all(engine, here, event, payload).await {
        Ok(under_way) => under_way,
        Err(why) => {
            tracing::error!(%why, here, event, "automatisations non lancées");
            return vec![Run::Failed];
        }
    };
    let mut runs = Vec::with_capacity(under_way.len());
    for run in under_way {
        runs.push(run.await.unwrap_or_else(|error| {
            tracing::error!(%error, here, event, "automatisation interrompue");
            Run::Failed
        }));
    }
    runs
}

/// The same without waiting for them, for what listens to Discord.
pub fn dispatch_soon(engine: &AEngine, here: &str, event: &'static str, payload: Value) {
    let (engine, here) = (engine.clone(), here.to_string());
    let runs = async move {
        dispatch(&engine, &here, event, payload).await;
    };
    // A task of its own would start again from zero.
    start(cascade::at(cascade::current(), runs));
}

/// Runs one automation, whatever its trigger listens to.
pub async fn run_one(
    engine: &AEngine,
    here: &str,
    workflow: &workflow::Model,
    payload: Value,
) -> Run {
    let server = match server::server(here).await {
        Ok(server) => server,
        Err(error) => {
            tracing::error!(%error, here, workflow = workflow.id, "automatisation non lancée");
            return Run::Failed;
        }
    };
    let Some(server) = &*server else {
        return Run::Skipped;
    };
    let data_id = data_server(&engine.db, here).await;
    let around = Around {
        engine,
        here,
        data_id: &data_id,
        workflow_id: &workflow.id,
        server,
    };
    run(around, workflow, &payload).await
}

/// Whether an automation of `here` listens to `event`, up to a minute late: for what has to
/// be remembered of each message.
pub async fn is_wanted(engine: &AEngine, here: &str, event: &str) -> bool {
    let data_id = data_server(&engine.db, here).await;
    let active = active_events::of(engine, &data_id).await;
    active
        .inspect_err(|error| tracing::warn!(%error, here, "automatisations actives illisibles"))
        .is_ok_and(|active| active.contains(event))
}

/// Waits for the runs under way, when the bot stops.
pub async fn finish() {
    places::finish().await;
}

/// Starts each automation in a task of its own: one that fails stops none of the others.
async fn start_all(
    engine: &AEngine,
    here: &str,
    event: &str,
    payload: Value,
) -> Result<Vec<JoinHandle<Run>>, Failed> {
    let db = &engine.db;
    if !servers::ran_lately(engine, here, WORKFLOWS).await? {
        return Ok(Vec::new());
    }
    let data_id = data_server(db, here).await;
    if !active_events::of(engine, &data_id).await?.contains(event) {
        return Ok(Vec::new());
    }
    // Only looked at now: the warning would be there at each message otherwise.
    let depth = cascade::current();
    if depth >= MOST_IN_A_ROW {
        tracing::warn!(here, event, depth, "cascade d'automatisations interrompue");
        return Ok(Vec::new());
    }
    let workflows = search!(workflow::Entity =>
        GuildId eq data_id.as_str(), Enabled eq true, TriggerEvent eq event)
    .all(db)
    .await?;
    if workflows.is_empty() {
        return Ok(Vec::new());
    }

    let kept = as_it_is_now::server(here, event, &payload)
        .await
        .map_err(base_discord::Refusal::from)?;
    let Some(server) = &*kept else {
        return Ok(Vec::new());
    };
    let wanted: Vec<_> = workflows
        .into_iter()
        .filter(|workflow| {
            let graph = Graph::of(&workflow.graph);
            // One that can't be read is started, for its failure to be told.
            graph.is_none_or(|graph| matching::is_for(server, &graph, &payload))
        })
        .collect();
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    as_it_is_now::renew_member(here, event, &payload).await;

    let payload = Arc::new(payload);
    let under_way = wanted.into_iter().map(|workflow| {
        let (engine, server) = (engine.clone(), Arc::clone(&kept));
        let (here, data_id) = (here.to_string(), data_id.clone());
        let payload = Arc::clone(&payload);
        let work = async move {
            let Some(server) = &*server else {
                return Run::Skipped;
            };
            let around = Around {
                engine: &engine,
                here: &here,
                data_id: &data_id,
                workflow_id: &workflow.id,
                server,
            };
            run(around, &workflow, &payload).await
        };
        start(cascade::at(depth, work))
    });
    Ok(under_way.collect())
}

/// Runs an automation one step further in the chain: its actions tell of what they do from
/// there.
async fn run(around: Around<'_>, workflow: &workflow::Model, payload: &Value) -> Run {
    let _place = places::one().await;
    let depth = cascade::current() + 1;
    let tried = cascade::at(depth, try_running(around, workflow, payload, depth));
    tried.await.unwrap_or_else(|error| {
        let event = &workflow.trigger_event;
        tracing::error!(%error, workflow = workflow.id, event, "automatisation en échec");
        Run::Failed
    })
}

async fn try_running(
    around: Around<'_>,
    workflow: &workflow::Model,
    payload: &Value,
    depth: u32,
) -> Result<Run, DbErr> {
    let db = &around.engine.db;
    let Some(graph) = Graph::of(&workflow.graph) else {
        return Err(DbErr::Custom("graphe illisible".to_string()));
    };
    let Some(mut given) = triggers::outputs_of(&around, &workflow.trigger_type, payload).await
    else {
        return Ok(Run::Skipped);
    };
    if !matching::is_first_time(db, workflow, &graph, payload).await? {
        return Ok(Run::Skipped);
    }
    // Counted only where it is read. A count that fails stops the run: a limit that can't be
    // checked must not let through the reward it protects.
    if graph.nodes.iter().any(|node| node.kind == "RunInfo") {
        let counted = count_run(&around, &given).await?;
        given.insert(RUN_INFO.to_string(), counted);
    }

    let begun = State {
        trigger_outputs: given.clone(),
        cascade_depth: Some(depth),
        origin_server: Some(around.here.to_string()),
        ..State::default()
    };
    let effects = Followed::new(Live { around }, payload, begun);
    let mut finished = engine::run(&graph, &effects, Start::Trigger(given)).await;
    // What goes on after a wait goes on from there, and on this server.
    finished.state.cascade_depth = Some(depth);
    finished.state.origin_server = Some(around.here.to_string());
    let recorded = Recorded {
        here: around.here,
        data_id: around.data_id,
        workflow_id: &workflow.id,
        payload,
        execution_id: effects.execution_id(),
        is_resumed: false,
    };
    recorded::save(around.engine, recorded, &finished).await?;
    Ok(match finished.outcome {
        Outcome::Completed => Run::Completed,
        Outcome::Suspended { .. } => Run::Suspended,
        Outcome::Failed(_) => Run::Failed,
    })
}

/// How many times it ran for the member of the trigger, this one included.
async fn count_run(around: &Around<'_>, given: &Outputs) -> Result<Value, DbErr> {
    let member_id = given.get("member").and_then(|member| member["id"].as_str());
    let (today, this_hour) = match member_id {
        Some(member_id) => {
            let zone = reading::server_info(around).await?.zone;
            member_runs::count(&around.engine.db, around.workflow_id, zone, member_id).await?
        }
        None => (0, 0),
    };
    Ok(json!({ "memberToday": today, "memberThisHour": this_hour }))
}
