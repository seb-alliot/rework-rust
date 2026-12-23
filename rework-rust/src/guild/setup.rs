//! `/api/dashboard/guilds/{guild_id}/setup`: what is set, what is missing and
//! where to set it, read from the settings themselves: a setting erased is to
//! do again. As the bot's `setupJourney.ts`, in the server's language.
use std::borrow::Cow;

use runique::prelude::serde_json::json;
use runique::{
    prelude::*,
    translation::{t, with_lang},
    utils::aliases::ADb,
};
use sea_orm::DerivePartialModel;

use super::{access::InGuild, language, not_found};
use crate::{
    common::response::{Failure, json_error},
    entities::{dashboard_feature_config as feature, guild, welcome_config},
};

/// The modules the steps depend on.
const MODULES: [&str; 4] = ["automod", "raid_protection", "tickets", "welcome_goodbye"];

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    log_channel_id: Option<String>,
    moderator_role_id: Option<String>,
    regulation_channel_id: Option<String>,
    timezone: String,
    language: Option<String>,
    ticket_category_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    ticket_channel_id: Option<String>,
    sanction_alert_channel_id: Option<String>,
    ticket_quota_open_enabled: bool,
}

#[derive(Serialize)]
pub struct Step<'a> {
    pub key: &'static str,
    /// The order of the groups is the advised one.
    pub group: &'static str,
    pub label: Cow<'static, str>,
    /// What the server gains: without it, a box to tick is a chore.
    pub why: Cow<'static, str>,
    pub done: bool,
    pub href: &'static str,
    /// What precisely is missing, when it isn't plain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Cow<'a, str>>,
}

impl Step<'_> {
    fn new(key: &'static str, group: &'static str, done: bool, href: &'static str) -> Self {
        Self {
            key,
            group,
            label: Cow::Borrowed(""),
            why: Cow::Borrowed(""),
            done,
            href,
            detail: None,
        }
    }

    fn with_texts(mut self, label: Cow<'static, str>, why: Cow<'static, str>) -> Self {
        self.label = label;
        self.why = why;
        self
    }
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
    let steps = progress.spoken_steps(id).await;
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

    /// In the language of the server `id`, theirs.
    pub async fn spoken_steps(&self, id: &str) -> Vec<Step<'_>> {
        let lang = language::spoken(id, self.settings.language.as_deref()).await;
        with_lang(lang, async { self.steps() }).await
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
        build_steps(&self.settings, &enabled, self.welcomes)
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

fn build_steps<'a>(
    settings: &'a Settings,
    enabled: &dyn Fn(&str) -> bool,
    welcomes: bool,
) -> Vec<Step<'a>> {
    let has = |value: &Option<String>| is_filled(value.as_deref());
    let missing: Vec<Cow<str>> = [
        (
            &settings.ticket_category_id,
            t("bot.y4_setupJourney_detail_category"),
        ),
        (
            &settings.ticket_staff_role_id,
            t("bot.y4_setupJourney_detail_staff_role"),
        ),
        (
            &settings.ticket_channel_id,
            t("bot.y4_setupJourney_detail_panel_channel"),
        ),
    ]
    .into_iter()
    .filter(|(value, _)| !has(value))
    .map(|(_, name)| name)
    .collect();

    vec![
        // Always done, on purpose: a progress that starts at one is finished
        // more often. The server is only recorded once the bot is on it.
        Step::new("installed", "essentiel", true, "/").with_texts(
            t("bot.y4_setupJourney_installed_label"),
            t("bot.y4_setupJourney_installed_why"),
        ),
        Step::new(
            "logs",
            "essentiel",
            has(&settings.log_channel_id),
            "/logs/config",
        )
        .with_texts(t("bot.setup_step_logs_label"), t("bot.setup_step_logs_why")),
        Step::new(
            "moderator-role",
            "essentiel",
            has(&settings.moderator_role_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            t("bot.setup_step_moderator_role_label"),
            t("bot.setup_step_moderator_role_why"),
        ),
        // It has a default: recalled so that nobody finds the offset later.
        Step {
            detail: Some(Cow::Borrowed(settings.timezone.as_str())),
            ..Step::new(
                "timezone",
                "essentiel",
                is_filled(Some(settings.timezone.as_str())),
                "/management",
            )
            .with_texts(
                t("bot.setup_step_timezone_label"),
                t("bot.setup_step_timezone_why"),
            )
        },
        Step::new(
            "regulation",
            "moderation",
            has(&settings.regulation_channel_id),
            "/regulation",
        )
        .with_texts(
            t("bot.setup_step_regulation_label"),
            t("bot.setup_step_regulation_why"),
        ),
        Step::new(
            "security",
            "moderation",
            enabled("automod") && enabled("raid_protection"),
            "/security/quick-setup",
        )
        .with_texts(
            t("bot.setup_step_security_label"),
            t("bot.y4_setupJourney_security_why"),
        ),
        Step::new(
            "sanction-alerts",
            "moderation",
            has(&settings.sanction_alert_channel_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            t("bot.setup_step_sanction_alerts_label"),
            t("bot.setup_step_sanction_alerts_why"),
        ),
        Step {
            detail: (!missing.is_empty()).then(|| Cow::Owned(missing.join(", "))),
            ..Step::new(
                "tickets",
                "engagement",
                enabled("tickets") && missing.is_empty(),
                "/tickets/config",
            )
            .with_texts(
                t("bot.setup_step_tickets_label"),
                t("bot.setup_step_tickets_why"),
            )
        },
        Step::new(
            "ticket-quotas",
            "engagement",
            settings.ticket_quota_open_enabled,
            "/tickets/config",
        )
        .with_texts(
            t("bot.setup_step_ticket_quotas_label"),
            t("bot.setup_step_ticket_quotas_why"),
        ),
        // The message leaves from the welcome's own channel, not the
        // announcements' one.
        Step::new(
            "welcome",
            "engagement",
            enabled("welcome_goodbye") && welcomes,
            "/announcement/welcome",
        )
        .with_texts(
            t("bot.setup_step_welcome_label"),
            t("bot.setup_step_welcome_why"),
        ),
    ]
}

/// Holds a value that can be used.
fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}
