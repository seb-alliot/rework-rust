//! `/staff/config`: the roles and channels the staff runs with, and how
//! warnings turn into a demotion. They are settings of the server itself,
//! even inside a network.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::sea_orm::{ActiveValue, DerivePartialModel};
use runique::{http::request::Request as Page, prelude::*, translation::t, utils::aliases::ADb};

use super::{enter, record_write};
use crate::formulaires::{DisciplineSettings, StaffPlaces};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{is_truthy, number};
use entities_servers::guild;
use form_shared::{
    sent_columns::{checked, keep_unsent},
    why_refused,
};
use guild_core::access::InGuild;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub base_staff_role_id: Option<&'a str>,
    pub test_staff_role_id: Option<&'a str>,
    pub former_staff_role_id: Option<&'a str>,
    pub chief_staff_role_id: Option<&'a str>,
    pub chief_staff_user_id: Option<&'a str>,
    pub meeting_announcement_channel_id: Option<&'a str>,
    pub meeting_voice_channel_id: Option<&'a str>,
    pub staff_announcement_channel_id: Option<&'a str>,
    pub warns_to_demote: i32,
    pub warns_to_blacklist: i32,
    pub blacklist_permanent_by_default: bool,
    pub action_mode: &'a str,
    pub demote_remove_all_roles: bool,
}

#[derive(Serialize)]
struct ConfigAnswer<'a> {
    config: ShownSettings<'a>,
}

impl<'a> ConfigAnswer<'a> {
    fn of(server: &'a KeptSettings) -> Self {
        Self {
            config: settings_as_json(server),
        }
    }
}

/// The columns of the server these settings are read from.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct KeptSettings {
    base_staff_role_id: Option<String>,
    test_staff_role_id: Option<String>,
    former_staff_role_id: Option<String>,
    chief_staff_role_id: Option<String>,
    chief_staff_user_id: Option<String>,
    meeting_announcement_channel_id: Option<String>,
    meeting_voice_channel_id: Option<String>,
    staff_announcement_channel_id: Option<String>,
    warns_to_demote: i32,
    warns_to_blacklist: i32,
    blacklist_permanent_by_default: bool,
    action_mode: String,
    demote_remove_all_roles: bool,
}

impl From<guild::Model> for KeptSettings {
    fn from(server: guild::Model) -> Self {
        Self {
            base_staff_role_id: server.base_staff_role_id,
            test_staff_role_id: server.test_staff_role_id,
            former_staff_role_id: server.former_staff_role_id,
            chief_staff_role_id: server.chief_staff_role_id,
            chief_staff_user_id: server.chief_staff_user_id,
            meeting_announcement_channel_id: server.meeting_announcement_channel_id,
            meeting_voice_channel_id: server.meeting_voice_channel_id,
            staff_announcement_channel_id: server.staff_announcement_channel_id,
            warns_to_demote: server.warns_to_demote,
            warns_to_blacklist: server.warns_to_blacklist,
            blacklist_permanent_by_default: server.blacklist_permanent_by_default,
            action_mode: server.action_mode,
            demote_remove_all_roles: server.demote_remove_all_roles,
        }
    }
}

/// The settings of the server `guild_id`.
async fn kept_settings(db: &ADb, guild_id: &str) -> Result<KeptSettings, Failure> {
    guild::Entity::find_by_id(guild_id)
        .into_partial_model::<KeptSettings>()
        .one(db)
        .await?
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found")))
}

fn settings_as_json(server: &KeptSettings) -> ShownSettings<'_> {
    ShownSettings {
        base_staff_role_id: server.base_staff_role_id.as_deref(),
        test_staff_role_id: server.test_staff_role_id.as_deref(),
        former_staff_role_id: server.former_staff_role_id.as_deref(),
        chief_staff_role_id: server.chief_staff_role_id.as_deref(),
        chief_staff_user_id: server.chief_staff_user_id.as_deref(),
        meeting_announcement_channel_id: server.meeting_announcement_channel_id.as_deref(),
        meeting_voice_channel_id: server.meeting_voice_channel_id.as_deref(),
        staff_announcement_channel_id: server.staff_announcement_channel_id.as_deref(),
        warns_to_demote: server.warns_to_demote,
        warns_to_blacklist: server.warns_to_blacklist,
        blacklist_permanent_by_default: server.blacklist_permanent_by_default,
        action_mode: &server.action_mode,
        demote_remove_all_roles: server.demote_remove_all_roles,
    }
}

/// `GET /staff/config`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let server = kept_settings(db, &member.guild_id).await?;
    Ok(Json(ConfigAnswer::of(&server)).into_response())
}

/// The settings a write sends: those it leaves out stay as they are.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    /// A role, a channel or a member.
    fn id(&self, name: &str) -> ActiveValue<Option<String>> {
        let sent = self.0.get(name);
        sent.map_or(NotSet, |sent| {
            Set(StaffPlaces::id_in(sent.as_str().unwrap_or_default()))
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
            Set(mode.unwrap_or(DisciplineSettings::USUAL_MODE).to_string())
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
    let server = KeptSettings::from(changes.update(db).await?);
    record_saved_settings(&engine, &member, &server).await;
    Ok(Json(ConfigAnswer::of(&server)).into_response())
}

/// Saves the roles and the channels `sent` from the page.
pub async fn change_places_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: StaffPlaces,
    request: &Page,
) -> Result<Response, Failure> {
    enter(&engine.db, member).await?;
    keep_unsent::<StaffPlaces>(sent.forms_mut(), request, &[]);
    save_sent(engine, member, sent, request).await
}

/// Saves what the warnings lead to, as `sent` from the page.
pub async fn change_discipline_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: DisciplineSettings,
    request: &Page,
) -> Result<Response, Failure> {
    enter(&engine.db, member).await?;
    sent.with_whole_numbers();
    let boxes = &DisciplineSettings::BOXES;
    keep_unsent::<DisciplineSettings>(sent.forms_mut(), request, boxes);
    save_sent(engine, member, sent, request).await
}

async fn save_sent<F>(
    engine: &AEngine,
    member: &InGuild,
    sent: F,
    request: &Page,
) -> Result<Response, Failure>
where
    F: RuniqueForm + FormEntity<Entity = guild::Entity>,
{
    let db = &engine.db;
    let form = checked(sent, request).await?;
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    let server = kept_settings(db, &member.guild_id).await?;
    record_saved_settings(engine, member, &server).await;
    Ok(Json(ConfigAnswer::of(&server)).into_response())
}

/// Tells the journal how the staff of `server` is now set.
async fn record_saved_settings(engine: &AEngine, member: &InGuild, server: &KeptSettings) {
    let role = |id| Option::as_deref(id).unwrap_or("aucun");
    let details = format!(
        "Configuration staff mise à jour (Rôles: {}/{}, Sanctions: {} warns p. démo / {} warns p. bl, Mode: {})",
        role(&server.base_staff_role_id),
        role(&server.test_staff_role_id),
        server.warns_to_demote,
        server.warns_to_blacklist,
        server.action_mode,
    );
    record_write(engine, member, "Mise à jour config staff", &details).await;
}
