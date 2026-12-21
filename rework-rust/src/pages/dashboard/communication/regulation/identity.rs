//! The sign-in with Discord that finds the members with two accounts.
use runique::prelude::*;

use super::arrival::Lists;
use crate::pages::dashboard::shared::{
    form_choices::{Choice, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::text,
};

const LEVELS: [(&str, &str); 4] = [
    ("LINK", "da_level_link"),
    ("LOW", "da_level_low"),
    ("MEDIUM", "da_level_medium"),
    ("HIGH", "da_level_high"),
];

/// `/verification`: a module of its own, off until it is first turned on here,
/// and whose route closes with it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    verification_enabled: bool,
    verification_mode: String,
    verification_action: String,
    verification_channel_id: Option<String>,
    verification_fallback_channel_id: Option<String>,
    verification_role_id: Option<String>,
    verification_log_channel_id: Option<String>,
    verification_embed_title: Option<String>,
    verification_embed_desc: Option<String>,
    verification_embed_color: Option<String>,
    verification_on_join: bool,
    verification_save_ip: bool,
    verification_save_device: bool,
    verification_level_command: String,
    verification_level_join: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            verification_enabled: false,
            verification_mode: "EMBED".to_string(),
            verification_action: "NOTIFY_STAFF".to_string(),
            verification_channel_id: None,
            verification_fallback_channel_id: None,
            verification_role_id: None,
            verification_log_channel_id: None,
            verification_embed_title: None,
            verification_embed_desc: None,
            verification_embed_color: None,
            verification_on_join: true,
            verification_save_ip: true,
            verification_save_device: true,
            verification_level_command: "HIGH".to_string(),
            verification_level_join: "HIGH".to_string(),
        }
    }
}

/// As `components/regulation/identity.html` takes it.
#[derive(Serialize)]
pub struct Identity {
    is_on: bool,
    /// Whether its module runs, apart from its own switch.
    is_module_on: bool,
    modes: Vec<SelectOption>,
    actions: Vec<SelectOption>,
    command_levels: Vec<SelectOption>,
    join_levels: Vec<SelectOption>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    channel_id: String,
    fallback_channel_id: String,
    log_channel_id: String,
    role_id: String,
    title: String,
    description: String,
    color: String,
    checks_newcomers: bool,
    keeps_ip: bool,
    keeps_device: bool,
}

impl Identity {
    pub async fn ask(visit: &Visit, lists: &Lists) -> Self {
        let answer = visit.ask_bot::<Settings>("/verification").await;
        let is_module_on = answer.is_some();
        let saved = answer.unwrap_or_default();
        let options = |list: &[(&str, &str)], picked: &str| -> Vec<SelectOption> {
            list.iter()
                .map(|(value, name)| SelectOption::of(value, name, *value == picked))
                .collect()
        };
        Self {
            is_on: saved.verification_enabled,
            is_module_on,
            modes: options(
                &[("DM", "da_mode_dm"), ("EMBED", "da_embed_button")],
                &saved.verification_mode,
            ),
            actions: options(
                &[
                    ("NOTIFY_STAFF", "da_notify_staff"),
                    ("AUTO_LINK", "da_auto_link"),
                ],
                &saved.verification_action,
            ),
            command_levels: options(&LEVELS, &saved.verification_level_command),
            join_levels: options(&LEVELS, &saved.verification_level_join),
            channels: keeping(
                lists.channels.clone(),
                &[
                    &saved.verification_channel_id,
                    &saved.verification_fallback_channel_id,
                    &saved.verification_log_channel_id,
                ],
                "#",
            ),
            roles: keeping(lists.roles.clone(), &[&saved.verification_role_id], "@"),
            channel_id: saved.verification_channel_id.unwrap_or_default(),
            fallback_channel_id: saved.verification_fallback_channel_id.unwrap_or_default(),
            log_channel_id: saved.verification_log_channel_id.unwrap_or_default(),
            role_id: saved.verification_role_id.unwrap_or_default(),
            title: saved
                .verification_embed_title
                .unwrap_or_else(|| text("da_default_embed_title")),
            description: saved.verification_embed_desc.unwrap_or_default(),
            color: saved
                .verification_embed_color
                .unwrap_or_else(|| "#5865F2".to_string()),
            checks_newcomers: saved.verification_on_join,
            keeps_ip: saved.verification_save_ip,
            keeps_device: saved.verification_save_device,
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }
}
