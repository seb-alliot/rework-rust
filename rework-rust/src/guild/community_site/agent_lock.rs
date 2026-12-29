//! The hold an agent has on a site while it writes there: the members then only read it,
//! until the agent gives it back, stops for a while or is interrupted. The bot sets it
//! and lifts it (`siteAgentLock.ts`), and keeps it in Redis for as long as it lasts.
use runique::prelude::{serde_json::json, *};

use base_cache::shared_with_bot;
use base_web::response::Failure;

/// Refuses a write on the site while an agent holds it, with what the agent does.
pub(crate) async fn check(engine: &AEngine, guild_id: &str) -> Result<(), Failure> {
    let key = format!("kotbo:site-agent:{guild_id}");
    match shared_with_bot::kept(engine, &key).await {
        Some(agent) => {
            let why = json!({ "error": "agent_locked", "agent": agent });
            Err(Failure::Refused(StatusCode::LOCKED, why))
        }
        None => Ok(()),
    }
}
