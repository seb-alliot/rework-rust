//! The form of the settings.
use runique::{http::request::Request as Page, prelude::*};

use super::{PATH, TEXTS};
use dashboard_frame::{
    layout::page_frame::Overview,
    visit::{member_visit::Visit, server_choices},
};
use entities_servers::guild;
use forms_server_settings::AlertSettings;
use guild_state::runtime;
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const FORM_TEXTS: &[&str] = &[
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "common_save",
    "nset_alert_channel_label",
    "nset_email_address_label",
    "nset_log_channel_hint",
    "nset_log_channel_label",
    "nset_moderator_readonly",
    "nset_moderator_role_hint",
    "nset_moderator_role_label",
    "nset_saved",
    "nset_section_discord_desc",
    "nset_section_discord_title",
    "nset_section_notifications_desc",
    "nset_section_notifications_title",
    "nset_section_security_title",
];

/// What `pages/dashboard/configuration/alert_settings.html` shows, with its
/// form apart; it has none when the settings can't be read.
#[derive(Serialize)]
pub(super) struct AlertsPage {
    description: String,
    may_manage: bool,
    modules: String,
    feeds: String,
    /// Where the usual settings are written back.
    reset: String,
    reset_question: String,
    text: &'static Texts,
}

/// What `_alert_settings_form.html` shows.
#[derive(Serialize)]
pub(super) struct SettingsForm {
    pub(super) form: AlertSettings,
    pub(super) action: String,
    pub(super) may_manage: bool,
    pub(super) has_emails: bool,
    pub(super) cloud_backup: Switch,
    pub(super) debug_log: Switch,
    pub(super) emails: Switch,
    pub(super) kill_switch: Switch,
    pub(super) text: &'static Texts,
    /// What the server has: the places that didn't change aren't written.
    #[serde(skip)]
    pub(super) places: Places,
}

#[derive(Serialize)]
pub(super) struct Switch {
    label: String,
    description: String,
    icon: &'static str,
}

/// The settings of the server the page shows too, `None` for nowhere.
#[derive(Default, PartialEq)]
pub(super) struct Places {
    pub(super) alerts: Option<String>,
    pub(super) logs: Option<String>,
    pub(super) moderators: Option<String>,
}

impl AlertsPage {
    pub(super) fn of(visit: &Visit, state: &Overview) -> Self {
        Self {
            description: text_with("nset_page_desc", &[("guild", &state.guild_name)]),
            may_manage: visit.member.access.can_manage_settings(),
            modules: text_with(
                "nset_summary_modules",
                &[("count", &state.modules.len().to_string())],
            ),
            // The state of a server lists no feed.
            feeds: text_with("nset_summary_feeds", &[("count", "0")]),
            reset: format!("{}/reset", link_to(visit.guild_id(), PATH)),
            reset_question: format!(
                "{}\n\n{}",
                text("nset_reset_confirm_title"),
                text("nset_reset_confirm_desc")
            ),
            text: kept_texts(TEXTS),
        }
    }
}

impl Places {
    pub(super) async fn of(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let saved = search!(guild::Entity => Id eq guild_id)
            .first(&engine.db)
            .await?;
        Ok(saved.map(Self::saved).unwrap_or_default())
    }

    fn saved(guild: guild::Model) -> Self {
        let chosen = |id: Option<String>| id.filter(|id| !id.is_empty());
        Self {
            alerts: chosen(guild.status_check_channel_id),
            logs: chosen(guild.log_channel_id),
            moderators: chosen(guild.moderator_role_id),
        }
    }
}

impl SettingsForm {
    /// The form as it was sent, or else as it was last saved.
    pub(super) async fn of(request: &Page, visit: &Visit) -> Result<Self, DbErr> {
        let (row, places, roles, channels) = tokio::join!(
            runtime(request.db(), visit.guild_id()),
            Places::of(&request.engine, visit.guild_id()),
            server_choices::roles(visit),
            server_choices::writable_channels(visit),
        );
        let (row, places) = (row?, places?);
        let roles = with_missing_choices(roles.unwrap_or_default(), &[&places.moderators], "@");
        let channels = with_missing_choices(
            channels.unwrap_or_default(),
            &[&places.alerts, &places.logs],
            "#",
        );
        let named = |choices: Vec<Choice>| choices.into_iter().map(|c| (c.id, c.name)).collect();

        let mut form = AlertSettings::from_model(request, AlertSettings::NAME, &row);
        form.offer(named(roles), named(channels));
        if !form.is_submitted() {
            for (name, place) in [
                (AlertSettings::MODERATOR_ROLE, &places.moderators),
                (AlertSettings::ALERT_CHANNEL, &places.alerts),
                (AlertSettings::LOG_CHANNEL, &places.logs),
            ] {
                form.add_value(name, place.as_deref().unwrap_or_default());
            }
        }
        Ok(Self::around(form, visit, places))
    }

    pub(super) fn around(form: AlertSettings, visit: &Visit, places: Places) -> Self {
        Self {
            has_emails: form.cleaned("email_enabled").unwrap_or_default(),
            form,
            action: link_to(visit.guild_id(), PATH),
            may_manage: visit.member.access.can_manage_settings(),
            cloud_backup: Switch::of("nset_cloud_backup", "upload"),
            debug_log: Switch::of("nset_debug", "bug"),
            emails: Switch::of("nset_email", "mail"),
            kill_switch: Switch::of("nset_kill_switch", "power"),
            text: kept_texts(FORM_TEXTS),
            places,
        }
    }
}

impl Switch {
    /// `about`: how the names of its two texts start.
    pub(super) fn of(about: &str, icon: &'static str) -> Self {
        Self {
            label: text(&format!("{about}_label")),
            description: text(&format!("{about}_desc")),
            icon,
        }
    }
}
