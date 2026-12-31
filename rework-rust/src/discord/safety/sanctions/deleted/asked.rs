//! What the TypeScript bot asks once a server no longer wants its messages remembered, or
//! once a member opted out.
use runique::prelude::serde_json::Value;

use super::kept_setting;
use discord_shared::{
    checks::failures::Failed,
    messages::deleted_messages,
    module::{Request, Requested},
};

pub const FORGET: Requested = Requested {
    name: "deleted_messages_forgotten",
    run: |request| Box::pin(forget(request)),
};

/// `{ userId }` for one member, `{}` for the whole server.
async fn forget(request: &Request) -> Result<Value, Failed> {
    let unreadable = Failed::Undelivered("messages à oublier illisibles");
    let Ok(guild_id) = request.guild_id.parse() else {
        return Err(unreadable);
    };
    let author_id = match request.body.get("userId") {
        None => None,
        Some(id) => match id.as_str().and_then(|id| id.parse().ok()) {
            Some(id) => Some(id),
            None => return Err(unreadable),
        },
    };
    // First: what is deleted meanwhile must not be remembered.
    kept_setting::forget(&request.guild_id);
    deleted_messages::forget(guild_id, author_id);
    Ok(Value::Null)
}
