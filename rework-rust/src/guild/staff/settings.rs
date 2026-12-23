//! `GET /staff/config`: the roles and channels the staff runs with, and how
//! warnings turn into a demotion. They are settings of the server itself,
//! even inside a network.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::enter;
use crate::{common::response::Failure, entities::guild, guild::access::InGuild};

/// `GET /staff/config`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(server) = guild::Entity::find_by_id(member.guild_id.clone())
        .one(db)
        .await?
    else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(json!({ "config": {
        "baseStaffRoleId": server.base_staff_role_id,
        "testStaffRoleId": server.test_staff_role_id,
        "formerStaffRoleId": server.former_staff_role_id,
        "chiefStaffRoleId": server.chief_staff_role_id,
        "chiefStaffUserId": server.chief_staff_user_id,
        "meetingAnnouncementChannelId": server.meeting_announcement_channel_id,
        "meetingVoiceChannelId": server.meeting_voice_channel_id,
        "staffAnnouncementChannelId": server.staff_announcement_channel_id,
        "warnsToDemote": server.warns_to_demote,
        "warnsToBlacklist": server.warns_to_blacklist,
        "blacklistPermanentByDefault": server.blacklist_permanent_by_default,
        "actionMode": server.action_mode,
        "demoteRemoveAllRoles": server.demote_remove_all_roles,
    } }))
    .into_response())
}
