//! `…/staff-server/{link_id}`: changing the link between a community's server
//! and its staff's, and undoing it. Either end may do both.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::ActiveValue;

use super::{enter_to_configure, enter_to_remove, inherited_plan, own_link};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_team::{
    staff_hierarchy as hierarchy, staff_server_link as link,
    staff_server_link::StaffServerSyncMode, staff_server_role_mapping as mapping,
};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct LinkInPath {
    link_id: String,
}

/// The fields of a link a write may change. One sent with something else than
/// it holds is refused.
struct Sent<'a>(&'a Map<String, Value>);

impl Sent<'_> {
    /// An identifier, or `null` for none.
    fn id(&self, name: &str) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(id)) => Ok(Set(Some(id.clone()))),
            Some(_) => Err(invalid()),
        }
    }

    fn switch(&self, name: &str) -> Result<ActiveValue<bool>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Bool(on)) => Ok(Set(*on)),
            Some(_) => Err(invalid()),
        }
    }

    fn sync_mode(&self) -> Result<ActiveValue<StaffServerSyncMode>, Failure> {
        let Some(mode) = self.0.get("syncMode") else {
            return Ok(NotSet);
        };
        mode.as_str()
            .and_then(|mode| mode.parse().ok())
            .map(Set)
            .ok_or_else(invalid)
    }
}

fn invalid() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t("api.payload_invalid"))
}

/// `PATCH /staff-server/{link_id}`. Turned on or off, the staff's server takes
/// or loses the plan of the community's.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    own_link(db, &member.guild_id, &link_id).await?;

    let nothing = Map::new();
    let sent = Sent(body.as_object().unwrap_or(&nothing));
    let changes = link::ActiveModel {
        id: Set(link_id),
        sync_mode: sent.sync_mode()?,
        simple_staff_role_id: sent.id("simpleStaffRoleId")?,
        main_log_channel_id: sent.id("mainLogChannelId")?,
        staff_log_channel_id: sent.id("staffLogChannelId")?,
        modlog_mirror_channel_id: sent.id("modlogMirrorChannelId")?,
        sanction_report_channel_id: sent.id("sanctionReportChannelId")?,
        internal_report_channel_id: sent.id("internalReportChannelId")?,
        recruitment_alert_channel_id: sent.id("recruitmentAlertChannelId")?,
        recruitment_on_staff_server: sent.switch("recruitmentOnStaffServer")?,
        separate_staff_pages: sent.switch("separateStaffPages")?,
        staff_recruitment_category_id: sent.id("staffRecruitmentCategoryId")?,
        onboarding_invite_enabled: sent.switch("onboardingInviteEnabled")?,
        onboarding_invite_channel_id: sent.id("onboardingInviteChannelId")?,
        offboarding_alert_channel_id: sent.id("offboardingAlertChannelId")?,
        enabled: sent.switch("enabled")?,
        ..Default::default()
    };
    let is_switched = changes.enabled.is_set();
    let changed = changes.update(db).await?;

    forget_ends(&engine, &changed).await;
    if is_switched {
        inherited_plan::follow(&engine, &changed.staff_guild_id).await?;
    }
    Ok(Json(link_as_json(db, &changed).await?).into_response())
}

/// `DELETE /staff-server/{link_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_remove(db, &member).await?;
    own_link(db, &member.guild_id, &link_id).await?;
    let removed = link::Entity::find_by_id(link_id.as_str()).one(db).await?;
    link::Entity::delete_by_id(link_id).exec(db).await?;

    if let Some(removed) = removed {
        forget_ends(&engine, &removed).await;
        inherited_plan::follow(&engine, &removed.staff_guild_id).await?;
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The bot keeps the links of a server for a while.
async fn forget_ends(engine: &AEngine, link: &link::Model) {
    tokio::join!(
        forget_server_at_once(engine, &link.main_guild_id),
        forget_server_at_once(engine, &link.staff_guild_id),
    );
}

/// A link with its role mappings and the hierarchy it is about.
async fn link_as_json(db: &ADb, link: &link::Model) -> Result<Value, DbErr> {
    let mappings = mapping::Entity::find()
        .filter(mapping::Column::LinkId.eq(link.id.as_str()))
        .order_by_asc(mapping::Column::Id)
        .all(db);
    let of_link = async {
        match link.hierarchy_id.as_deref() {
            Some(id) => hierarchy::Entity::find_by_id(id).one(db).await,
            None => Ok(None),
        }
    };
    let (mappings, hierarchy) = tokio::try_join!(mappings, of_link)?;
    let mut shown = link_columns(link);
    shown["roleMappings"] = mappings.iter().map(shown_mapping).collect();
    shown["hierarchy"] = hierarchy.as_ref().map(shown_hierarchy).into();
    Ok(shown)
}

/// The columns of a link.
pub(super) fn link_columns(link: &link::Model) -> Value {
    json!({
        "id": link.id,
        "mainGuildId": link.main_guild_id,
        "staffGuildId": link.staff_guild_id,
        "syncMode": link.sync_mode.db_value(),
        "hierarchyId": link.hierarchy_id,
        "simpleStaffRoleId": link.simple_staff_role_id,
        "mainLogChannelId": link.main_log_channel_id,
        "staffLogChannelId": link.staff_log_channel_id,
        "modlogMirrorChannelId": link.modlog_mirror_channel_id,
        "sanctionReportChannelId": link.sanction_report_channel_id,
        "internalReportChannelId": link.internal_report_channel_id,
        "recruitmentAlertChannelId": link.recruitment_alert_channel_id,
        "recruitmentOnStaffServer": link.recruitment_on_staff_server,
        "separateStaffPages": link.separate_staff_pages,
        "staffRecruitmentCategoryId": link.staff_recruitment_category_id,
        "onboardingInviteEnabled": link.onboarding_invite_enabled,
        "onboardingInviteChannelId": link.onboarding_invite_channel_id,
        "offboardingAlertChannelId": link.offboarding_alert_channel_id,
        "enabled": link.enabled,
        "createdByUserId": link.created_by_user_id,
        "createdAt": iso_date(&link.created_at),
        "updatedAt": iso_date(&link.updated_at),
    })
}

pub(super) fn shown_mapping(mapping: &mapping::Model) -> Value {
    json!({
        "id": mapping.id,
        "staffServerLinkId": mapping.link_id,
        "staffRoleId": mapping.staff_role_id,
        "mainDiscordRoleId": mapping.main_discord_role_id,
        "staffDiscordRoleId": mapping.staff_discord_role_id,
        "createdAt": iso_date(&mapping.created_at),
        "updatedAt": iso_date(&mapping.updated_at),
    })
}

pub(super) fn shown_hierarchy(hierarchy: &hierarchy::Model) -> Value {
    json!({
        "id": hierarchy.id,
        "guildId": hierarchy.guild_id,
        "name": hierarchy.name,
        "description": hierarchy.description,
        "color": hierarchy.color,
        "icon": hierarchy.icon,
        "sortOrder": hierarchy.sort_order,
        "parentHierarchyId": hierarchy.parent_hierarchy_id,
        "responsableUserId": hierarchy.responsable_user_id,
        "discordRoleId": hierarchy.discord_role_id,
        "poleRoleId": hierarchy.pole_role_id,
        "separatorRoleId": hierarchy.separator_role_id,
        "separatorStyle": hierarchy.separator_style,
        "isStaff": hierarchy.is_staff,
        "enabled": hierarchy.enabled,
        "createdAt": iso_date(&hierarchy.created_at),
        "updatedAt": iso_date(&hierarchy.updated_at),
    })
}
