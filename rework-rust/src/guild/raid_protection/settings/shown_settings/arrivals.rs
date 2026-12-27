//! Who comes in: the captcha, the shield, the raids and the locks.
use runique::prelude::{Serialize, serde_json::Value};

use base_writing::format::iso_date;
use entities_protection::raid_protection_config as settings;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrivals<'a> {
    pub captcha_enabled: bool,
    pub captcha_channel_id: Option<&'a str>,
    pub captcha_unverified_role_id: Option<&'a str>,
    pub captcha_verified_role_id: Option<&'a str>,
    pub captcha_timeout_minutes: i32,
    pub captcha_max_attempts: i32,
    pub captcha_fail_action: &'a str,
    pub captcha_log_channel_id: Option<&'a str>,
    pub captcha_mode: &'a str,
    pub captcha_voice_channel_id: Option<&'a str>,
    pub captcha_voice_locale: &'a str,
    pub captcha_voice_queue_limit: i32,
    pub captcha_trigger: &'a str,
    pub captcha_use_server_icon: bool,
    pub captcha_reminder_days: &'a [i32],
    pub shield_level: i32,
    pub shield_panel_channel_id: Option<&'a str>,
    pub shield_panel_message_id: Option<&'a str>,
    pub shield_status_channel_id: Option<&'a str>,
    pub shield_state: Option<&'a Value>,
    pub shield_changed_at: Option<String>,
    pub shield_changed_by: Option<&'a str>,
    pub anti_raid_enabled: bool,
    pub anti_raid_join_threshold: i32,
    pub anti_raid_join_window_sec: i32,
    pub anti_raid_action: &'a str,
    pub anti_raid_alert_channel_id: Option<&'a str>,
    pub anti_raid_auto_disable_minutes: i32,
    pub raid_mode_active: bool,
    pub raid_mode_activated_at: Option<String>,
    pub raid_mode_manual: bool,
    pub account_age_guard_enabled: bool,
    pub account_age_min_value: i32,
    pub account_age_min_unit: &'a str,
    pub account_age_action: &'a str,
    pub account_age_alert_channel_id: Option<&'a str>,
    pub account_age_message: &'a str,
    pub account_age_whitelist: &'a [String],
    pub join_lock_enabled: bool,
    pub join_lock_until: Option<String>,
    pub join_lock_kick: bool,
    pub join_lock_message: &'a str,
    pub dm_lock_enabled: bool,
    pub dm_lock_until: Option<String>,
}

impl<'a> Arrivals<'a> {
    pub(super) fn of(settings: &'a settings::Model) -> Self {
        Self {
            captcha_enabled: settings.captcha_enabled,
            captcha_channel_id: settings.captcha_channel_id.as_deref(),
            captcha_unverified_role_id: settings.captcha_unverified_role_id.as_deref(),
            captcha_verified_role_id: settings.captcha_verified_role_id.as_deref(),
            captcha_timeout_minutes: settings.captcha_timeout_minutes,
            captcha_max_attempts: settings.captcha_max_attempts,
            captcha_fail_action: &settings.captcha_fail_action,
            captcha_log_channel_id: settings.captcha_log_channel_id.as_deref(),
            captcha_mode: &settings.captcha_mode,
            captcha_voice_channel_id: settings.captcha_voice_channel_id.as_deref(),
            captcha_voice_locale: &settings.captcha_voice_locale,
            captcha_voice_queue_limit: settings.captcha_voice_queue_limit,
            captcha_trigger: &settings.captcha_trigger,
            captcha_use_server_icon: settings.captcha_use_server_icon,
            captcha_reminder_days: settings
                .captcha_reminder_days
                .as_deref()
                .unwrap_or_default(),
            shield_level: settings.shield_level,
            shield_panel_channel_id: settings.shield_panel_channel_id.as_deref(),
            shield_panel_message_id: settings.shield_panel_message_id.as_deref(),
            shield_status_channel_id: settings.shield_status_channel_id.as_deref(),
            shield_state: settings.shield_state.as_ref(),
            shield_changed_at: settings.shield_changed_at.as_ref().map(iso_date),
            shield_changed_by: settings.shield_changed_by.as_deref(),
            anti_raid_enabled: settings.anti_raid_enabled,
            anti_raid_join_threshold: settings.anti_raid_join_threshold,
            anti_raid_join_window_sec: settings.anti_raid_join_window_sec,
            anti_raid_action: &settings.anti_raid_action,
            anti_raid_alert_channel_id: settings.anti_raid_alert_channel_id.as_deref(),
            anti_raid_auto_disable_minutes: settings.anti_raid_auto_disable_minutes,
            raid_mode_active: settings.raid_mode_active,
            raid_mode_activated_at: settings.raid_mode_activated_at.as_ref().map(iso_date),
            raid_mode_manual: settings.raid_mode_manual,
            account_age_guard_enabled: settings.account_age_guard_enabled,
            account_age_min_value: settings.account_age_min_value,
            account_age_min_unit: &settings.account_age_min_unit,
            account_age_action: &settings.account_age_action,
            account_age_alert_channel_id: settings.account_age_alert_channel_id.as_deref(),
            account_age_message: &settings.account_age_message,
            account_age_whitelist: settings
                .account_age_whitelist
                .as_deref()
                .unwrap_or_default(),
            join_lock_enabled: settings.join_lock_enabled,
            join_lock_until: settings.join_lock_until.as_ref().map(iso_date),
            join_lock_kick: settings.join_lock_kick,
            join_lock_message: &settings.join_lock_message,
            dm_lock_enabled: settings.dm_lock_enabled,
            dm_lock_until: settings.dm_lock_until.as_ref().map(iso_date),
        }
    }
}
