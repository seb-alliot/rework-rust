//! Who moderates a server, for the buttons of the alerts and for the commands.
use runique::prelude::DbErr;
use twilight_model::guild::Permissions;

use crate::sending::calls::Call;
use guild_core::user::access::{rules, tutors_in_staff};

/// An administrator, or who has the role the server gives its moderators. Managing the
/// server isn't enough.
// Bot: interactionHandler.ts, `canModerate`.
pub async fn may_moderate(call: &Call, guild_id: &str) -> Result<bool, DbErr> {
    if is_admin(call) {
        return Ok(true);
    }
    let rules = rules(&call.engine.db, &[guild_id]).await?;
    let role = rules
        .get(guild_id)
        .and_then(|rules| rules.moderator_role_id.as_ref());
    Ok(role.is_some_and(|role| call.role_ids.contains(role)))
}

pub fn is_admin(call: &Call) -> bool {
    permissions_of(call).contains(Permissions::ADMINISTRATOR)
}

/// Whether Discord lets them change the server itself.
pub fn manages_server(call: &Call) -> bool {
    permissions_of(call).intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD)
}

/// Whether Discord lets them silence members.
pub fn may_silence(call: &Call) -> bool {
    permissions_of(call).intersects(Permissions::ADMINISTRATOR | Permissions::MODERATE_MEMBERS)
}

/// The staff, whoever may silence members, and the administrators.
// Bot: dc.ts, `canUseModerationTools`.
pub async fn helps_moderate(call: &Call, guild_id: &str) -> Result<bool, DbErr> {
    if may_silence(call) {
        return Ok(true);
    }
    let in_staff = tutors_in_staff(&call.engine.db, &call.user_id, guild_id).await?;
    Ok(in_staff.is_some())
}

fn permissions_of(call: &Call) -> Permissions {
    let own = call.member.as_ref().and_then(|member| member.permissions);
    own.unwrap_or(Permissions::empty())
}
