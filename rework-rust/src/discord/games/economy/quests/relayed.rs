//! What Discord doesn't tell, handed over by the TypeScript bot: all of it goes through its
//! bus, whichever bot did it.
use runique::prelude::{serde_json::Value, *};

use super::Doer;
use base_bot::told::cascade;
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};
use guild_progression::quests::Objective;

pub const EVENT: Requested = Requested {
    name: "quest_event",
    run: |request| Box::pin(receive(request)),
};

/// `{ event, payload, cascade }`: how many automations led to it comes along.
async fn receive(request: &Request) -> Result<Value, Failed> {
    let body = &request.body;
    let Some(event) = body["event"].as_str() else {
        return Err(Failed::Undelivered("événement de quête illisible"));
    };
    let depth = body["cascade"].as_u64().unwrap_or_default();
    let depth = u32::try_from(depth).unwrap_or(u32::MAX);
    let counted = count(&request.engine, &request.guild_id, event, &body["payload"]);
    cascade::at(depth, counted).await?;
    Ok(Value::Null)
}

async fn count(
    engine: &AEngine,
    guild_id: &str,
    event: &str,
    payload: &Value,
) -> Result<(), DbErr> {
    let text = |name: &str| payload[name].as_str();
    let channel = text("channelId").and_then(|id| id.parse().ok());
    let (objective, who, amount, channel) = match event {
        "reputation:given" => (Objective::GiveRep, "giverId", 1, channel),
        "giveaway:entry" => (Objective::GiveawaysJoined, "userId", 1, channel),
        "giveaway:winner" => (Objective::GiveawaysWon, "userId", 1, channel),
        "suggestion:created" => (Objective::SuggestionsSent, "userId", 1, channel),
        "ticket:created" => (Objective::TicketsOpened, "userId", 1, None),
        "level:up" => {
            let level = payload["level"].as_i64().unwrap_or_default();
            (Objective::LevelReached, "userId", level, None)
        }
        // For who invited: neither a bot nor themselves.
        "member:join:invite" => {
            let is_bot = payload["isBot"].as_bool() == Some(true);
            if is_bot || text("inviterId") == text("userId") {
                return Ok(());
            }
            (Objective::Invites, "inviterId", 1, None)
        }
        _ => {
            tracing::warn!(event, guild_id, "événement sans quête");
            return Ok(());
        }
    };
    let Some(user_id) = text(who) else {
        return Ok(());
    };
    let doer = Doer {
        engine,
        guild_id,
        user_id,
    };
    doer.did(objective, amount, channel).await
}
