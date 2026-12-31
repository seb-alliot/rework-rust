//! A graph being drawn, tried on the server without doing anything: its author reads each
//! step as a run would tell it.
// Bot: workflowService.ts, `testWorkflow`.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use crate::{
    effects::{Around, Live},
    reading,
};
use base_database::data_server::data_server;
use base_discord::{Refusal, server_content::server};
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};
use entities_automations::{workflow, workflow_execution as execution};
use guild_workflows::{
    checking::trial::{self, AskedTrial, TrialAnswer},
    engine::dry_run::{self, Plan, Sample, Source},
    graph::{
        Graph,
        filters::{channels_of, roles_of},
    },
    state::{Outcome, RUN_INFO, Step},
    values::{ChannelValue, MessageValue, RoleValue},
};

pub const TRY: Requested = Requested {
    name: trial::TEST,
    run: |request| Box::pin(answer(request)),
};

/// As the page of the editor reads it.
#[derive(Serialize)]
struct Tried<'a> {
    status: &'static str,
    steps: &'a [Step],
    error: Option<&'a str>,
    /// The event that really served.
    source: Source,
}

async fn answer(request: &Request) -> Result<Value, Failed> {
    Ok(json!(try_graph(request).await?))
}

async fn try_graph(request: &Request) -> Result<TrialAnswer, Failed> {
    const UNREADABLE: Failed = Failed::Undelivered("essai illisible");

    let asked = AskedTrial::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let graph = Graph::of(&asked.graph).ok_or(UNREADABLE)?;
    let trigger = graph.trigger().ok_or(UNREADABLE)?;
    let (db, here) = (&request.engine.db, request.guild_id.as_str());
    let server = server::server(here).await.map_err(Refusal::from)?;
    let Some(server) = &*server else {
        return Ok(TrialAnswer::ServerUnknown);
    };
    let data_id = data_server(db, here).await;
    let around = Around {
        engine: &request.engine,
        here,
        data_id: &data_id,
        workflow_id: "",
        server,
    };

    let plan = dry_run::plan(&asked.user_id, asked.member_id.as_deref(), asked.source);
    let Some(sample) = sample(&around, &graph, plan).await else {
        return Ok(TrialAnswer::MemberGone);
    };
    let workflow_id = asked.workflow_id.as_deref();
    let last = match workflow_id.filter(|_| plan.source == Source::Last) {
        Some(workflow_id) => last_outputs(db, &data_id, workflow_id, &trigger.kind).await?,
        None => None,
    };
    let source = if last.is_some() {
        Source::Last
    } else {
        Source::Sample
    };
    let mut outputs = last.unwrap_or_else(|| dry_run::sample_outputs(&trigger.kind, &sample));
    let counts_runs = graph.nodes.iter().any(|node| node.kind == "RunInfo");
    if counts_runs && outputs.get(RUN_INFO).is_none_or(Value::is_null) {
        let first = json!({ "memberToday": 1, "memberThisHour": 1 });
        outputs.insert(RUN_INFO.to_string(), first);
    }

    let finished = dry_run::run(&graph, &Live { around }, &sample, outputs).await;
    let (status, error) = match &finished.outcome {
        Outcome::Completed => ("COMPLETED", None),
        Outcome::Failed(why) => ("FAILED", Some(why.as_str())),
        Outcome::Suspended { .. } => ("SUSPENDED", None),
    };
    let steps = finished.steps.as_slice();
    Ok(TrialAnswer::Done(json!(Tried {
        status,
        steps,
        error,
        source,
    })))
}

/// Who and what plays the event: those the trigger listens to, else the first ones that
/// come. `None` when the chosen member left.
async fn sample(around: &Around<'_>, graph: &Graph, plan: Plan<'_>) -> Option<Sample> {
    let member = reading::member(around, plan.member_id).await;
    if member.is_none() && plan.is_chosen {
        return None;
    }
    let channel = channel(around, graph).await;
    let role = role(around, graph);
    let message = MessageValue {
        id: "0".to_string(),
        content: "Message d'essai".to_string(),
        channel_id: channel
            .as_ref()
            .map_or_else(String::new, |on| on.id.clone()),
        author_id: plan.member_id.to_string(),
        attachment_count: Some(0),
    };
    Some(Sample {
        member,
        channel,
        role,
        message: Some(message),
    })
}

async fn channel(around: &Around<'_>, graph: &Graph) -> Option<ChannelValue> {
    let server = around.server;
    let listened_to = channels_of(graph);
    let system = server.protection.system_channel_id.as_deref();
    let known = listened_to.iter().map(String::as_str).chain(system);
    let mut known = known.filter_map(|id| server.channel(id));
    let usual = || {
        let mut channels = server.channels.iter();
        channels.find(|channel| channel.takes_messages() && !channel.is_thread())
    };
    let chosen = known.next().or_else(usual)?;
    reading::channel(around, &chosen.id).await
}

fn role(around: &Around<'_>, graph: &Graph) -> Option<RoleValue> {
    let server = around.server;
    let listened_to = roles_of(graph);
    let mut known = listened_to
        .iter()
        .filter_map(|id| reading::found::role_on(server, id));
    let usual = || server.roles.iter().find(|role| !server.is_everyone(role));
    known.next().or_else(usual).map(reading::found::role_value)
}

/// What started the last run of the workflow, `None` when it never ran or when its trigger
/// was another one.
async fn last_outputs(
    db: &ADb,
    data_id: &str,
    workflow_id: &str,
    kind: &str,
) -> Result<Option<Map<String, Value>>, DbErr> {
    let is_the_same = search!(workflow::Entity =>
        Id eq workflow_id, GuildId eq data_id, TriggerType eq kind)
    .count(db)
    .await?
        > 0;
    if !is_the_same {
        return Ok(None);
    }
    let context: Option<Option<Value>> = search!(execution::Entity =>
        WorkflowId eq workflow_id, GuildId eq data_id, desc StartedAt)
    .into_select()
    .select_only()
    .column(execution::Column::Context)
    .into_tuple()
    .one(db)
    .await?;
    let context = context.flatten().unwrap_or_default();
    Ok(context["triggerOutputs"].as_object().cloned())
}
