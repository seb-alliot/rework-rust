//! What the dashboard asks, which only this bot knows once it has the module: how AegisAI
//! answers, what waits, and the sending of the old messages.
// Bot: aegis.ts, `/aegis/status`; admin/aegisTraining.ts.
use runique::prelude::serde_json::{Value, json};

use super::{api, past::training, queue};
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};

/// `{ api, queue }`.
pub const STATUS: Requested = Requested {
    name: "aegis_status",
    run: |request| Box::pin(async move { Ok(status(request)) }),
};

/// `{ started, alreadyRunning }`, or `{ refused }` with why. Without `guildId` in the
/// request, for all the servers that agreed.
pub const SEND_HISTORY: Requested = Requested {
    name: "aegis_training_sync",
    run: |request| Box::pin(send_history(request)),
};

fn status(request: &Request) -> Value {
    json!({
        "api": api::status(),
        "queue": queue::state(&request.engine),
    })
}

async fn send_history(request: &Request) -> Result<Value, Failed> {
    if !api::is_set() {
        let why = "La clé AegisAI est absente : rien ne peut être envoyé.";
        return Ok(json!({ "refused": why }));
    }
    queue::start(&request.engine);
    let guild_id = request.body["guildId"].as_str();
    let started = training::start(&request.engine, guild_id).await?;
    Ok(json!(started))
}
