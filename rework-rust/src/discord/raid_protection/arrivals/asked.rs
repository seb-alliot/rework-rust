//! What the TypeScript bot asks of the arrivals: its own listeners wait for the verdict
//! before they give roles or say hello, and the dashboard ends the raid mode through it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::refused;
use base_discord::server_content::server;
use discord_shared::{
    failures::Failed,
    module::{Request, Requested},
};
use guild_raid_protection::arrivals::{admitted, forget_recent, verdict_on};

/// Nobody checked them and they are still there: they were let in. Checking them this late
/// would count their arrival in a raid it has nothing to do with.
const LATE_MS: i64 = 60_000;

pub const VERDICT: Requested = Requested {
    name: "arrival_verdict",
    run: |request| Box::pin(answer(request)),
};

pub const RAID_OVER: Requested = Requested {
    name: "raid_mode_over",
    run: |request| Box::pin(start_again(request)),
};

/// `{ userId, joinedAt }`, in milliseconds. Asked before Discord tells this bot of the
/// arrival, the checks begin here and the event finds them under way.
async fn answer(request: &Request) -> Result<Value, Failed> {
    let (engine, guild_id) = (&request.engine, request.guild_id.as_str());
    let Some(user_id) = request.body["userId"].as_str() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    let joined_ms = request.body["joinedAt"].as_i64();
    let is_admitted = match verdict_on(guild_id, user_id, joined_ms).await {
        Some(is_admitted) => is_admitted,
        None if joined_ms.is_some_and(|at| Utc::now().timestamp_millis() - at > LATE_MS) => true,
        None => {
            let member = server::ask_member(guild_id, user_id).await;
            match member.map_err(refused)? {
                Some(member) => admitted(engine, guild_id, &member).await,
                // Gone by themselves.
                None => true,
            }
        }
    };
    Ok(json!({ "admitted": is_admitted }))
}

async fn start_again(request: &Request) -> Result<Value, Failed> {
    forget_recent(&request.guild_id);
    Ok(Value::Null)
}
