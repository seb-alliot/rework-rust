//! `/api/dashboard/guilds/{guild_id}/setup`: what is set, what is missing and
//! where to set it, read from the settings themselves: a setting erased is to
//! do again. As the bot's `setupJourney.ts`, but in the visitor's language.
mod routes;
mod steps;

pub use routes::routes;
pub use steps::Step;

use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use base_web::response::{Failure, json_error};
use entities_servers::{guild, welcome_config};
use entities_settings::dashboard_feature_config as feature;
use guild_core::{access::InGuild, not_found};
use steps::{engagement_steps, essential_steps, is_filled, moderation_steps};

/// The modules the steps depend on.
const MODULES: [&str; 4] = ["automod", "raid_protection", "tickets", "welcome_goodbye"];

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    log_channel_id: Option<String>,
    moderator_role_id: Option<String>,
    regulation_channel_id: Option<String>,
    timezone: String,
    ticket_category_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    ticket_channel_id: Option<String>,
    sanction_alert_channel_id: Option<String>,
    ticket_quota_open_enabled: bool,
}

pub async fn setup_journey(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    if !member.access.can_manage_settings() {
        return Ok(json_error(StatusCode::FORBIDDEN, &t("api.forbidden")));
    }
    let id = member.guild_id.as_str();
    let Some(progress) = Progress::read(&engine.db, id).await? else {
        return Ok(not_found());
    };
    let steps = progress.steps();
    let done = steps.iter().filter(|step| step.done).count();
    Ok(Json(json!({
        "steps": steps,
        "progress": { "done": done, "total": steps.len() },
    }))
    .into_response())
}

/// Whether nothing is left to set: the menu then drops the page.
pub async fn is_done(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let progress = Progress::read(db, guild_id).await?;
    Ok(progress.is_some_and(|progress| progress.steps().iter().all(|step| step.done)))
}

/// What the steps are read from.
pub struct Progress {
    settings: Settings,
    modules: Vec<(String, bool)>,
    welcomes: bool,
}

impl Progress {
    /// `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, id: &str) -> Result<Option<Self>, DbErr> {
        let (settings, modules, welcome) = tokio::try_join!(
            guild::Entity::find_by_id(id)
                .into_partial_model::<Settings>()
                .one(db),
            stored_module_states(db, id),
            welcome_config::Entity::find()
                .select_only()
                .columns([
                    welcome_config::Column::WelcomeEnabled,
                    welcome_config::Column::WelcomeChannelId,
                ])
                .filter(welcome_config::Column::GuildId.eq(id))
                .into_tuple::<(bool, Option<String>)>()
                .one(db),
        )?;
        Ok(settings.map(|settings| Self {
            settings,
            modules,
            welcomes: welcome.is_some_and(|(on, channel)| on && is_filled(channel.as_deref())),
        }))
    }

    /// In the language of the moment.
    pub fn steps(&self) -> Vec<Step<'_>> {
        // A module without its line runs: a new server isn't all switched off.
        let enabled = |key: &str| {
            self.modules
                .iter()
                .find(|(found, _)| found == key)
                .is_none_or(|(_, enabled)| *enabled)
        };
        let mut steps = essential_steps(&self.settings);
        steps.extend(moderation_steps(&self.settings, enabled));
        steps.extend(engagement_steps(&self.settings, enabled, self.welcomes));
        steps
    }
}

/// The states of the `MODULES` the server has a line for.
async fn stored_module_states(db: &ADb, guild_id: &str) -> Result<Vec<(String, bool)>, DbErr> {
    feature::Entity::find()
        .select_only()
        .columns([feature::Column::FeatureKey, feature::Column::Enabled])
        .filter(feature::Column::GuildId.eq(guild_id))
        .filter(feature::Column::FeatureKey.is_in(MODULES))
        .into_tuple()
        .all(db)
        .await
}
