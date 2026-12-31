//! `POST /workflows/test`: the graph being drawn, tried without doing anything. What the
//! engine reads of the server is held by the bot, which runs the trial.
// Bot: api/routes/dashboard/workflows.ts.
use runique::{
    axum::{body::Body, http},
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{graph_of, runnable};
use crate::{Doing, WORKFLOWS, engine::dry_run::Source, enter, refused, sent_workflow::graph_in};
use base_bot::relay::forward_to_bot;
use base_redis::asked_of_bot::{Unanswered, ask};
use base_web::{request::json_and_request, response::Failure};
use base_writing::format::is_discord_id;
use guild_core::access::{InGuild, Own};

/// The name of what the bot is asked.
pub const TEST: &str = "workflow_test";

/// A run is stopped after 15 seconds, and a trial goes past its waits.
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// What the bot is told of the trial.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskedTrial {
    pub graph: Value,
    /// The workflow being changed, `None` for a new one.
    pub workflow_id: Option<String>,
    /// Who tries it.
    pub user_id: String,
    /// The member chosen to play the one of the event.
    pub member_id: Option<String>,
    pub source: Source,
}

/// What the bot says of it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrialAnswer {
    /// As the page shows it.
    Done(Value),
    ServerUnknown,
    /// The chosen member left.
    MemberGone,
}

/// `{ graph, workflowId?, memberId?, source? }`
pub async fn test(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Response> {
    let (sent, request) = json_and_request(request).await?;
    let tried = by_bot(&engine, &member, &sent).await;
    match tried.map_err(IntoResponse::into_response)? {
        Some(result) => Ok(Json(json!({ "test": result })).into_response()),
        None => Ok(forward_to_bot(request).await),
    }
}

/// `None` while the workflows are still with the TypeScript bot, which has its own trial.
async fn by_bot(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    let graph = graph_in(sent)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.workflow_graph_invalid"))?;
    runnable(&graph_of(&graph)?)?;

    let text = |key: &str| sent.get(key).and_then(Value::as_str);
    let asked = AskedTrial {
        graph,
        workflow_id: text("workflowId")
            .filter(|id| !id.is_empty())
            .map(str::to_string),
        user_id: member.session.user_id.clone(),
        member_id: text("memberId")
            .filter(|id| is_discord_id(id))
            .map(str::to_string),
        source: match text("source") {
            Some("last") => Source::Last,
            _ => Source::Sample,
        },
    };
    let guild_id = member.guild_id.as_str();
    let answered = ask(
        engine,
        WORKFLOWS,
        TEST,
        guild_id,
        json!(asked),
        LONGEST_WAIT,
    )
    .await;
    let why = match answered {
        Ok(answer) => return result_in(answer, guild_id).map(Some),
        Err(Unanswered::NotTakenOver) => return Ok(None),
        Err(why) => why,
    };
    tracing::error!(?why, guild_id, "essai d'une automatisation sans réponse");
    Err(match why {
        Unanswered::Failed(_) => failed(),
        Unanswered::TooSlow => refused(
            StatusCode::GATEWAY_TIMEOUT,
            "api.workflow_check_unavailable",
        ),
        _ => refused(
            StatusCode::SERVICE_UNAVAILABLE,
            "api.workflow_check_unavailable",
        ),
    })
}

fn result_in(answer: Value, guild_id: &str) -> Result<Value, Failure> {
    match TrialAnswer::deserialize(answer) {
        Ok(TrialAnswer::Done(result)) => Ok(result),
        Ok(TrialAnswer::ServerUnknown) => Err(refused(
            StatusCode::NOT_FOUND,
            "api.discord_server_not_found",
        )),
        Ok(TrialAnswer::MemberGone) => Err(refused(StatusCode::NOT_FOUND, "api.ghost_prune_gone")),
        Err(error) => {
            tracing::error!(%error, guild_id, "essai d'une automatisation illisible");
            Err(failed())
        }
    }
}

fn failed() -> Failure {
    refused(
        StatusCode::INTERNAL_SERVER_ERROR,
        "api.workflow_test_failed",
    )
}
