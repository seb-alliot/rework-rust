//! What happens in the other modules, handed over by the TypeScript bot: all of it goes
//! through its bus.
// Bot: workflow/forwardToRust.ts.
use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, Deserialize, serde_json::Value, tracing};

use crate::launching;
use base_bot::told::cascade;
use base_redis::connection::shared_redis;
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};

/// Longer than what is handed over may wait.
const REMEMBERED_SECONDS: u64 = 3600;

pub const EVENT: Requested = Requested {
    name: "workflow_event",
    run: |request| Box::pin(receive(request)),
};

#[derive(Deserialize)]
struct Told {
    id: String,
    event: String,
    payload: Value,
    /// How many automations led to it.
    #[serde(default)]
    cascade: u32,
}

/// Answers at once: nobody waits for the runs.
async fn receive(request: &Request) -> Result<Value, Failed> {
    let Ok(told) = Told::deserialize(&request.body) else {
        return Err(Failed::Undelivered("événement illisible"));
    };
    if !is_first(&request.engine, &told.id).await {
        return Ok(Value::Null);
    }
    let (engine, here) = (request.engine.clone(), request.guild_id.clone());
    let depth = told.cascade;
    launching::start(cascade::at(depth, async move {
        launching::dispatch(&engine, &here, &told.event, told.payload).await;
    }));
    Ok(Value::Null)
}

/// Whether the event comes for the first time. Redis silent, it does: it is read from there
/// once, and lost otherwise.
async fn is_first(engine: &AEngine, id: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(REMEMBERED_SECONDS));
    let key = format!("workflow-event:{id}");
    let set: RedisResult<Option<String>> = redis.set_options(key, "1", only_first).await;
    match set {
        Ok(set) => set.is_some(),
        Err(error) => {
            tracing::warn!(%error, id, "événement d'automatisation impossible à réserver");
            true
        }
    }
}
