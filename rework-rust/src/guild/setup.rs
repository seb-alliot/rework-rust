//! `/api/dashboard/guilds/{guild_id}/setup`: what is set, what is missing and
//! where to set it, read from the settings themselves: a setting erased is to
//! do again. As the bot's `setupJourney.ts`, in French as it answers.
use std::borrow::Cow;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;
use serde_json::json;

use super::{access::InGuild, not_found};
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
    ticket_category_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    ticket_channel_id: Option<String>,
    sanction_alert_channel_id: Option<String>,
    ticket_quota_open_enabled: bool,
}

#[derive(Serialize)]
struct Step<'a> {
    key: &'static str,
    /// The order of the groups is the advised one.
    group: &'static str,
    label: &'static str,
    /// What the server gains: without it, a box to tick is a chore.
    why: &'static str,
    done: bool,
    href: &'static str,
    /// What precisely is missing, when it isn't plain.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<Cow<'a, str>>,
}

impl Step<'_> {
    fn new(key: &'static str, group: &'static str, done: bool, href: &'static str) -> Self {
        Self {
            key,
            group,
            label: "",
            why: "",
            done,
            href,
            detail: None,
        }
    }

    fn with_texts(mut self, label: &'static str, why: &'static str) -> Self {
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
        return Ok(json_error(StatusCode::FORBIDDEN, "Accès refusé"));
    }
    let id = member.guild_id.as_str();
    let (settings, modules, welcome) = tokio::try_join!(
        guild::Entity::find_by_id(id)
            .into_partial_model::<Settings>()
            .one(&engine.db),
        stored_module_states(&engine.db, id),
        welcome_config::Entity::find()
            .select_only()
            .columns([
                welcome_config::Column::WelcomeEnabled,
                welcome_config::Column::WelcomeChannelId,
            ])
            .filter(welcome_config::Column::GuildId.eq(id))
            .into_tuple::<(bool, Option<String>)>()
            .one(&engine.db),
    )?;
    let Some(settings) = settings else {
        return Ok(not_found());
    };
    // A module without its line runs: a new server isn't all switched off.
    let enabled = |key: &str| {
        modules
            .iter()
            .find(|(found, _)| found == key)
            .is_none_or(|(_, enabled)| *enabled)
    };
    let welcomes = welcome.is_some_and(|(on, channel)| on && is_filled(channel.as_deref()));

    let steps = build_steps(&settings, &enabled, welcomes);
    let done = steps.iter().filter(|step| step.done).count();
    Ok(Json(json!({
        "steps": steps,
        "progress": { "done": done, "total": steps.len() },
    }))
    .into_response())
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
    let missing: Vec<&str> = [
        (&settings.ticket_category_id, "catégorie"),
        (&settings.ticket_staff_role_id, "rôle du staff"),
        (&settings.ticket_channel_id, "salon du panneau"),
    ]
    .into_iter()
    .filter(|(value, _)| !has(value))
    .map(|(_, name)| name)
    .collect();

    vec![
        // Always done, on purpose: a progress that starts at one is finished
        // more often. The server is only recorded once the bot is on it.
        Step::new("installed", "essentiel", true, "/").with_texts(
            "Kotbo ajouté au serveur",
            "C'est fait : le bot est sur le serveur et ce tableau de bord y est relié.",
        ),
        Step::new("logs", "essentiel", has(&settings.log_channel_id), "/logs/config").with_texts(
            "Salon de logs",
            "Sans lui, aucune trace de ce que fait le bot ni de ce qui se passe sur le serveur.",
        ),
        Step::new(
            "moderator-role",
            "essentiel",
            has(&settings.moderator_role_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            "Rôle modérateur",
            "Il décide qui peut sanctionner et prendre en charge un ticket. Sans lui, seuls les administrateurs le peuvent.",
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
                "Fuseau horaire",
                "Le bot tourne en UTC : sans fuseau, toute date affichée ou saisie est décalée.",
            )
        },
        Step::new(
            "regulation",
            "moderation",
            has(&settings.regulation_channel_id),
            "/regulation",
        )
        .with_texts(
            "Règlement publié",
            "Une sanction sans règle écrite se conteste. Le règlement sert aussi de référence aux rapports.",
        ),
        Step::new(
            "security",
            "moderation",
            enabled("automod") && enabled("raid_protection"),
            "/security/quick-setup",
        )
        .with_texts(
            "Protection activée",
            "Filtres AutoMod et anti-raid. Un niveau de protection les règle tous d'un coup.",
        ),
        Step::new(
            "sanction-alerts",
            "moderation",
            has(&settings.sanction_alert_channel_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            "Salon des alertes de sanction",
            "Le staff voit passer les sanctions au lieu de les découvrir dans le casier.",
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
                "Tickets opérationnels",
                "Catégorie, rôle du staff et salon du panneau : sans les trois, un membre ne peut pas ouvrir de ticket.",
            )
        },
        Step::new(
            "ticket-quotas",
            "engagement",
            settings.ticket_quota_open_enabled,
            "/tickets/config",
        )
        .with_texts(
            "Quotas de tickets",
            "Sans quota, rien n'empêche un membre d'ouvrir dix tickets d'affilée.",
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
            "Accueil des arrivants",
            "Un serveur qui n'accueille pas perd la moitié de ses arrivants dans la première heure.",
        ),
    ]
}

/// Holds a value that can be used.
fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}
