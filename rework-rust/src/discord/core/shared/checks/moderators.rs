//! Who may press the buttons of the alerts.
// Bot: interactionHandler.ts, `canModerate`.
use runique::prelude::DbErr;
use twilight_model::guild::Permissions;

use crate::sending::calls::Call;
use guild_core::user::access::rules;

/// An administrator, or who has the role the server gives its moderators. Managing the
/// server isn't enough.
pub async fn may_moderate(call: &Call, guild_id: &str) -> Result<bool, DbErr> {
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    if permissions.is_some_and(|permissions| permissions.contains(Permissions::ADMINISTRATOR)) {
        return Ok(true);
    }
    let rules = rules(&call.engine.db, &[guild_id]).await?;
    let role = rules
        .get(guild_id)
        .and_then(|rules| rules.moderator_role_id.as_ref());
    Ok(role.is_some_and(|role| call.role_ids.contains(role)))
}
