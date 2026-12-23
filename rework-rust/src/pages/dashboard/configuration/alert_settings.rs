//! `/dashboard/{guild_id}/alerts`: who opens the dashboard besides the
//! administrators, where the bot raises its alerts, and what it reports.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::common::response::Failure;
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/alert_settings.html";
const PATH: &str = "/alerts";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "common_save",
    "member_search_clear",
    "member_search_no_results",
    "nset_admin_only_error",
    "nset_alert_channel_label",
    "nset_channel_placeholder",
    "nset_email_address_label",
    "nset_email_placeholder",
    "nset_log_channel_hint",
    "nset_log_channel_label",
    "nset_log_channel_placeholder",
    "nset_moderator_readonly",
    "nset_moderator_role_hint",
    "nset_moderator_role_label",
    "nset_moderator_role_placeholder",
    "nset_page_title",
    "nset_reset_button",
    "nset_reset_desc",
    "nset_reset_title",
    "nset_reset_confirm_button",
    "nset_section_discord_desc",
    "nset_section_discord_title",
    "nset_section_notifications_desc",
    "nset_section_notifications_title",
    "nset_section_security_title",
    "nset_status_offline",
    "nset_status_offline_desc",
    "nset_status_online",
    "nset_status_online_desc",
    "nset_status_title",
    "nset_summary_title",
    "sea_load_error",
    "sea_retry",
];

/// `/state`, of which this page reads the alerts.
#[derive(Deserialize)]
struct Answer {
    notifications: Saved,
    #[serde(default)]
    feeds: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Saved {
    /// A mention, or the name of a channel that was never picked.
    discord_channel: String,
    email: String,
    email_enabled: bool,
    cloud_backup: bool,
    debug_log: bool,
    kill_switch_enabled: bool,
}

/// What `pages/dashboard/configuration/alert_settings.html` shows.
#[derive(Serialize)]
struct AlertsPage {
    description: String,
    may_manage: bool,
    modules: String,
    /// `None` when the bot doesn't answer.
    settings: Option<Settings>,
    text: Texts,
}

#[derive(Serialize)]
struct Settings {
    moderator_role_id: String,
    roles: Vec<Choice>,
    alert_channel_id: String,
    log_channel_id: String,
    channels: Vec<Choice>,
    switches: Vec<Switch>,
    emails: Switch,
    email: String,
    kill_switch: Switch,
    feeds: String,
    reset: Reset,
}

#[derive(Serialize)]
struct Switch {
    name: &'static str,
    label: String,
    description: String,
    icon: &'static str,
    is_on: bool,
}

/// The usual settings, written at once.
#[derive(Serialize)]
struct Reset {
    question: String,
    alerts: Value,
    places: Value,
}

pub async fn alert_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (answer, roles, channels) = tokio::join!(
        read_state::<Answer>(&visit),
        form_choices::roles(&visit),
        form_choices::writable_channels(&visit),
    );
    let page = AlertsPage {
        description: text_with("nset_page_desc", &[("guild", &state.guild_name)]),
        may_manage: visit.member.access.can_manage_settings(),
        modules: text_with(
            "nset_summary_modules",
            &[("count", &state.modules.len().to_string())],
        ),
        settings: answer.map(|answer| {
            Settings::of(
                answer,
                &state.moderator_role_id,
                &state.log_channel_id,
                roles.unwrap_or_default(),
                channels.unwrap_or_default(),
            )
        }),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "alerts", &page).await)
}

impl Settings {
    fn of(
        Answer {
            notifications: saved,
            feeds,
        }: Answer,
        role: &str,
        log_channel: &str,
        roles: Vec<Choice>,
        channels: Vec<Choice>,
    ) -> Self {
        let id = |id: &str| Some(id.to_string()).filter(|id| !id.is_empty());
        let alert_channel: String = saved
            .discord_channel
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        Self {
            roles: keeping(roles, &[&id(role)], "@"),
            channels: keeping(channels, &[&id(&alert_channel), &id(log_channel)], "#"),
            moderator_role_id: role.to_string(),
            alert_channel_id: alert_channel,
            log_channel_id: log_channel.to_string(),
            switches: vec![
                Switch::of(
                    "cloudBackup",
                    "nset_cloud_backup",
                    "upload",
                    saved.cloud_backup,
                ),
                Switch::of("debugLog", "nset_debug", "bug", saved.debug_log),
            ],
            emails: Switch::of("emailEnabled", "nset_email", "mail", saved.email_enabled),
            email: saved.email,
            kill_switch: Switch::of(
                "killSwitchEnabled",
                "nset_kill_switch",
                "power",
                saved.kill_switch_enabled,
            ),
            feeds: text_with("nset_summary_feeds", &[("count", &feeds.len().to_string())]),
            reset: Reset {
                question: format!(
                    "{}\n\n{}",
                    text("nset_reset_confirm_title"),
                    text("nset_reset_confirm_desc")
                ),
                alerts: json!({
                    "discordChannel": "",
                    "email": "",
                    "emailEnabled": false,
                    "cloudBackup": true,
                    "debugLog": false,
                    "killSwitchEnabled": false,
                    "severityByModule": [],
                }),
                places: json!({
                    "discordChannel": null,
                    "logChannelId": null,
                    "moderatorRoleId": null,
                }),
            },
        }
    }
}

impl Switch {
    /// `about`: how the names of its two texts start.
    fn of(name: &'static str, about: &str, icon: &'static str, is_on: bool) -> Self {
        Self {
            name,
            label: text(&format!("{about}_label")),
            description: text(&format!("{about}_desc")),
            icon,
            is_on,
        }
    }
}
