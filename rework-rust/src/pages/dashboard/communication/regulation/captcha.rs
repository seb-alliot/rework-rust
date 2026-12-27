//! The code a newcomer reads or hears before getting in.
use runique::prelude::*;

use super::arrival::Lists;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use page_settings_cards::{Row, captcha_reminder_days, open_messages_warning};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
};

/// `/raid-protection`, of which this page reads the captcha.
#[derive(Deserialize)]
struct Answer {
    config: Settings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    captcha_enabled: bool,
    captcha_mode: String,
    captcha_channel_id: Option<String>,
    captcha_unverified_role_id: Option<String>,
    captcha_verified_role_id: Option<String>,
    captcha_log_channel_id: Option<String>,
    captcha_voice_channel_id: Option<String>,
    captcha_voice_locale: String,
    captcha_voice_queue_limit: i64,
    captcha_timeout_minutes: i64,
    captcha_max_attempts: i64,
    captcha_fail_action: String,
    captcha_reminder_days: Vec<i64>,
    dm_lock_enabled: bool,
}

/// As `components/regulation/captcha.html` takes it.
#[derive(Serialize)]
pub struct Captcha {
    is_on: bool,
    modes: Vec<SelectOption>,
    channel: Picked,
    unverified_role: Picked,
    verified_role: Picked,
    log_channel: Picked,
    voice_channel: Picked,
    languages: Vec<SelectOption>,
    queue_limit: i64,
    timeout: i64,
    attempts: i64,
    failures: Vec<SelectOption>,
    /// Shown while newcomers are left long enough to write to the members.
    open_messages: Option<Row>,
    reminder_days: Row,
}

/// A channel or a role, among those of the server.
#[derive(Serialize)]
struct Picked {
    id: String,
    choices: Vec<Choice>,
}

impl Picked {
    fn of(saved: Option<String>, choices: &[Choice], mark: &str) -> Self {
        Self {
            choices: with_missing_choices(choices.to_vec(), &[&saved], mark),
            id: saved.unwrap_or_default(),
        }
    }
}

impl Captcha {
    pub async fn ask(visit: &Visit, lists: &Lists) -> Option<Self> {
        let saved = read_answer::<Answer>(raid_protection::settings::read(
            visit.engine(),
            Own(visit.member.clone()),
        ))
        .await?
        .config;
        let options = |list: &[(&str, &str)], picked: &str| -> Vec<SelectOption> {
            list.iter()
                .map(|&(value, name)| SelectOption::of(value, name, value == picked))
                .collect()
        };
        let channel = |id| Picked::of(id, &lists.channels, "#");
        let role = |id| Picked::of(id, &lists.roles, "@");
        Some(Self {
            is_on: saved.captcha_enabled,
            modes: options(
                &[
                    ("IMAGE", "cap_mode_image"),
                    ("KEYPAD", "cap_mode_keypad"),
                    ("VOICE", "cap_mode_voice"),
                ],
                &saved.captcha_mode,
            ),
            channel: channel(saved.captcha_channel_id),
            unverified_role: role(saved.captcha_unverified_role_id),
            verified_role: role(saved.captcha_verified_role_id),
            log_channel: channel(saved.captcha_log_channel_id),
            voice_channel: Picked::of(saved.captcha_voice_channel_id, &lists.voice, "🔊"),
            languages: options(
                &[("FR", "cap_lang_fr"), ("EN", "cap_lang_en")],
                &saved.captcha_voice_locale,
            ),
            queue_limit: saved.captcha_voice_queue_limit,
            timeout: saved.captcha_timeout_minutes,
            attempts: saved.captcha_max_attempts,
            failures: options(
                &[("KICK", "arx_age_action_kick"), ("BAN", "cap_ban")],
                &saved.captcha_fail_action,
            ),
            open_messages: (!saved.dm_lock_enabled)
                .then(|| open_messages_warning(saved.captcha_timeout_minutes)),
            reminder_days: captcha_reminder_days(&saved.captcha_reminder_days),
        })
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }
}
