//! `/staff/config`: the roles and channels the staff runs with, and how
//! warnings turn into a demotion. They are settings of the server itself,
//! even inside a network.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::ActiveValue;

use super::{enter, written};
use crate::{
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{is_truthy, number},
    },
    entities::guild,
    guild::access::InGuild,
};

const USUAL_MODE: &str = "MANUAL";

fn shown(server: &guild::Model) -> Value {
    json!({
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
    })
}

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
    Ok(Json(json!({ "config": shown(&server) })).into_response())
}

/// The settings a write sends: those it leaves out stay as they are.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    /// A role, a channel or a member, alone or in a mention; none for anything
    /// without a digit.
    fn id(&self, name: &str) -> ActiveValue<Option<String>> {
        self.0.get(name).map_or(NotSet, |sent| {
            let sent = sent.as_str().unwrap_or_default();
            let id: String = sent.chars().filter(char::is_ascii_digit).collect();
            Set((!id.is_empty()).then_some(id))
        })
    }

    /// A number of warnings, none for what isn't one.
    fn warnings(&self, name: &str) -> ActiveValue<i32> {
        let sent = self.0.get(name);
        sent.map_or(NotSet, |sent| Set(number(Some(sent)).unwrap_or(0.0) as i32))
    }

    fn switch(&self, name: &str) -> ActiveValue<bool> {
        let sent = self.0.get(name);
        sent.map_or(NotSet, |sent| Set(is_truthy(sent)))
    }

    fn mode(&self) -> ActiveValue<String> {
        self.0.get("actionMode").map_or(NotSet, |sent| {
            let mode = sent.as_str().filter(|mode| !mode.is_empty());
            Set(mode.unwrap_or(USUAL_MODE).to_string())
        })
    }
}

/// `PATCH /staff/config`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;

    let sent = Sent(&sent);
    let changes = guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        base_staff_role_id: sent.id("baseStaffRoleId"),
        test_staff_role_id: sent.id("testStaffRoleId"),
        former_staff_role_id: sent.id("formerStaffRoleId"),
        chief_staff_role_id: sent.id("chiefStaffRoleId"),
        chief_staff_user_id: sent.id("chiefStaffUserId"),
        meeting_announcement_channel_id: sent.id("meetingAnnouncementChannelId"),
        meeting_voice_channel_id: sent.id("meetingVoiceChannelId"),
        staff_announcement_channel_id: sent.id("staffAnnouncementChannelId"),
        warns_to_demote: sent.warnings("warnsToDemote"),
        warns_to_blacklist: sent.warnings("warnsToBlacklist"),
        blacklist_permanent_by_default: sent.switch("blacklistPermanentByDefault"),
        action_mode: sent.mode(),
        demote_remove_all_roles: sent.switch("demoteRemoveAllRoles"),
        ..Default::default()
    };
    // `enter` refused a server the database doesn't know.
    let server = changes.update(db).await?;

    let role = |id: &Option<String>| id.clone().unwrap_or_else(|| "aucun".to_string());
    let details = format!(
        "Configuration staff mise à jour (Rôles: {}/{}, Sanctions: {} warns p. démo / {} warns p. bl, Mode: {})",
        role(&server.base_staff_role_id),
        role(&server.test_staff_role_id),
        server.warns_to_demote,
        server.warns_to_blacklist,
        server.action_mode,
    );
    written(&engine, &member, "Mise à jour config staff", &details).await;
    Ok(Json(json!({ "config": shown(&server) })).into_response())
}
