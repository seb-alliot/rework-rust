//! [`role_gifts::give`] for what the bot gives without the staff: no automation takes it for
//! the gesture of somebody (`grantAutomaticRole`).
use runique::prelude::AEngine;

use crate::role_gifts::{self, NotGiven};
use base_discord::server_content::server;
use base_redis::role_echoes;

pub async fn give(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    hours: Option<i32>,
    reason: &str,
) -> Result<bool, NotGiven> {
    let member = server::member(guild_id, user_id).await;
    let member = member.as_ref().ok().and_then(|member| (**member).as_ref());
    // Discord says nothing of a role they already have: the next gesture of the staff would
    // be taken for this one.
    let is_new = member.is_some_and(|member| !member.has_role(role_id));
    if is_new {
        role_echoes::expect(engine, guild_id, user_id, role_id).await;
    }
    let given = role_gifts::give(&engine.db, guild_id, user_id, role_id, hours, reason).await;
    if is_new && !matches!(given, Ok(true)) {
        role_echoes::forget(engine, guild_id, user_id, role_id).await;
    }
    given
}
