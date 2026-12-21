//! What the routes of a module check once the member is in: the module runs,
//! and its section is open to them.
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use serde_json::json;

use super::rights::{self, Rights, RightsMap};
use crate::{
    common::response::Failure,
    discord::server,
    entities::guild,
    guild::{access::InGuild, modules},
    settings::SETTINGS,
};

/// The modules the setup of a server configures before anything is paid for:
/// their routes stay open until it ends, even with the module off. The bot keeps
/// the same list (`WIZARD_CONFIG_SEGMENTS`).
const SET_UP_FIRST: [&str; 2] = ["logs", "quests"];

/// The member's rights in the sections of a server where the module runs.
pub struct Sections(RightsMap);

impl Sections {
    /// Refuses a server the database doesn't know, and one where `module` is off.
    pub async fn of(db: &ADb, member: &InGuild, module: &str) -> Result<Self, Failure> {
        Self::read(db, member, Some(module)).await
    }

    /// The same whatever runs: for the page a module is turned on from.
    pub async fn of_any_module(db: &ADb, member: &InGuild) -> Result<Self, Failure> {
        Self::read(db, member, None).await
    }

    async fn read(db: &ADb, member: &InGuild, module: Option<&str>) -> Result<Self, Failure> {
        let id = member.guild_id.as_str();
        let Some(guild) = search!(guild::Entity => Id eq id).first(db).await? else {
            let why = t("api.guild_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        };
        let (features, running) = super::of_server(db, &guild).await?;
        if let Some(module) = module {
            let is_being_set_up = SETTINGS.onboarding
                && guild.onboarding_completed_at.is_none()
                && SET_UP_FIRST.contains(&module);
            if running.get(module) == Some(&false) && !is_being_set_up {
                return Err(module_off(module));
            }
        }

        let access = member.access;
        // Discord tells the member's roles: an administrator needs none.
        let (server, me) = if access.can_manage_settings() {
            (None, None)
        } else {
            let (server, me) = tokio::try_join!(
                server::server(id),
                server::member(id, &member.session.user_id)
            )?;
            (Some(server), Some(me))
        };
        let rights = rights::of_member(
            db,
            id,
            access,
            &member.session.user_id,
            server.as_deref().and_then(Option::as_ref),
            me.as_deref().and_then(Option::as_ref),
            &features,
        )
        .await?;
        Ok(Self(rights))
    }

    /// The rights in the section `key`, none in a section that doesn't exist.
    pub fn rights(&self, key: &str) -> Rights {
        self.0.get(key).copied().unwrap_or_default()
    }
}

/// The dashboard offers to turn the module on when it reads `module_disabled`.
fn module_off(key: &str) -> Failure {
    let name = modules::find(key).map_or(key, |module| module.name.as_str());
    let why = json!({
        "error": tf("api.module_off", &[name]),
        "code": "module_disabled",
        "moduleKey": key,
    });
    Failure::Refused(StatusCode::FORBIDDEN, why)
}

/// The rules of the section `key` close it to the member.
pub fn closed(key: &str) -> Failure {
    let why = json!({
        "error": t("api.section_closed"),
        "code": "feature_denied",
        "featureKey": key,
    });
    Failure::Refused(StatusCode::FORBIDDEN, why)
}

/// Neither an administrator nor allowed by the section's rules.
pub fn admins_only() -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, &t("api.admins_only"))
}
