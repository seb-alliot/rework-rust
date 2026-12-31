//! `…/staff-server/{link_id}`: changing the link between a community's server
//! and its staff's, and undoing it. Either end may do both.
use runique::{
    prelude::{
        serde_json::{Map, Value, to_value},
        *,
    },
    sea_orm::{ActiveValue, TransactionTrait},
};

use super::{
    enter_to_configure, enter_to_remove,
    inherited_plan::{Followed, follow_in, tell_followed},
    own_link,
    shown_link::{ShownHierarchy, ShownLink, ShownMapping},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use entities_games::economy_config;
use entities_team::{
    staff_hierarchy as hierarchy, staff_server_link as link,
    staff_server_link::StaffServerSyncMode, staff_server_role_mapping as mapping,
};
use guild_core::{access::Own, network::data_server_of};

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
    Failure::wrong("api.payload_invalid")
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
    let (_, staff_id) = own_link(db, &member.guild_id, &link_id).await?;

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
    let data_id = data_server_of(db, &staff_id, economy_config::Entity).await;
    let transaction = db.begin().await?;
    let changed = changes.update(&transaction).await?;
    let followed = if is_switched {
        follow_in(&transaction, &staff_id, data_id).await?
    } else {
        Followed::Unchanged
    };
    transaction.commit().await?;

    forget_ends(&engine, &changed.main_guild_id, &staff_id).await;
    tell_followed(&engine, &staff_id, followed).await;
    Ok(Json(link_value(db, &changed).await?).into_response())
}

/// `DELETE /staff-server/{link_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_remove(db, &member).await?;
    let ends = own_link(db, &member.guild_id, &link_id).await?;
    undo(&engine, &link_id, &ends).await?;
    Ok(done())
}

/// Undoes the link between the community's server and its staff's, in that order in `ends`.
pub async fn undo(
    engine: &AEngine,
    link_id: &str,
    (main_id, staff_id): &(String, String),
) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server_of(db, staff_id, economy_config::Entity).await;
    let transaction = db.begin().await?;
    link::Entity::delete_by_id(link_id)
        .exec(&transaction)
        .await?;
    let followed = follow_in(&transaction, staff_id, data_id).await?;
    transaction.commit().await?;

    forget_ends(engine, main_id, staff_id).await;
    tell_followed(engine, staff_id, followed).await;
    Ok(())
}

/// The bot keeps the links of a server for a while.
pub async fn forget_ends(engine: &AEngine, main_id: &str, staff_id: &str) {
    tokio::join!(
        forget_server_at_once(engine, main_id),
        forget_server_at_once(engine, staff_id),
    );
}

/// A link as answered, with its role mappings and the hierarchy it is about.
pub(super) async fn link_value(db: &ADb, link: &link::Model) -> Result<Value, Failure> {
    let mappings = search!(mapping::Entity => LinkId eq link.id.as_str(), asc Id).all(db);
    let of_link = async {
        match link.hierarchy_id.as_deref() {
            Some(id) => search!(hierarchy::Entity => Id eq id).first(db).await,
            None => Ok(None),
        }
    };
    let (mappings, hierarchy) = tokio::try_join!(mappings, of_link)?;
    let link = ChangedLink {
        link: link.into(),
        role_mappings: mappings.iter().map(ShownMapping::from).collect(),
        hierarchy: hierarchy.as_ref().map(ShownHierarchy::from),
    };
    Ok(to_value(link)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChangedLink<'a> {
    #[serde(flatten)]
    link: ShownLink<'a>,
    role_mappings: Vec<ShownMapping<'a>>,
    hierarchy: Option<ShownHierarchy<'a>>,
}
