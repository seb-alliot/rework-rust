//! What members report, and the scams and invitations the bot watches for.
use runique::prelude::Serialize;

use entities_protection::raid_protection_config as settings;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Watched<'a> {
    pub reports_enabled: bool,
    pub reports_channel_id: Option<&'a str>,
    pub reports_cooldown_sec: i32,
    pub reports_anonymous: bool,
    pub reports_grouping: &'a str,
    pub reports_grouping_window_h: i32,
    pub reports_threads: bool,
    pub reports_notify_reporter: &'a str,
    pub reports_trusted_role_id: Option<&'a str>,
    pub reports_mod_role_id: Option<&'a str>,
    pub reports_abuse_action: &'a str,
    pub reports_abuse_threshold: i32,
    pub reports_abuse_window_days: i32,
    pub tag_role_enabled: bool,
    pub tag_role_id: Option<&'a str>,
    pub scam_filter_enabled: bool,
    pub scam_filter_action: &'a str,
    pub scam_filter_timeout_min: i32,
    pub scam_filter_custom_domains: &'a [String],
    pub scam_filter_whitelist: &'a [String],
    pub scam_filter_alert_channel_id: Option<&'a str>,
    pub scam_image_filter_enabled: bool,
    pub scam_qr_filter_enabled: bool,
    pub scam_qr_trusted_messages: i32,
    pub scam_ocr_enabled: bool,
    pub invite_guard_enabled: bool,
    pub invite_emergency_enabled: bool,
    pub invite_require_unitary: bool,
    pub invite_validation_enabled: bool,
    pub invite_spam_threshold: i32,
    pub invite_spam_window_sec: i32,
    pub invite_alert_channel_id: Option<&'a str>,
    pub invite_bypass_role_ids: &'a [String],
    pub invite_auto_limit: Option<i32>,
}

impl<'a> Watched<'a> {
    pub(super) fn of(settings: &'a settings::Model) -> Self {
        Self {
            reports_enabled: settings.reports_enabled,
            reports_channel_id: settings.reports_channel_id.as_deref(),
            reports_cooldown_sec: settings.reports_cooldown_sec,
            reports_anonymous: settings.reports_anonymous,
            reports_grouping: &settings.reports_grouping,
            reports_grouping_window_h: settings.reports_grouping_window_h,
            reports_threads: settings.reports_threads,
            reports_notify_reporter: &settings.reports_notify_reporter,
            reports_trusted_role_id: settings.reports_trusted_role_id.as_deref(),
            reports_mod_role_id: settings.reports_mod_role_id.as_deref(),
            reports_abuse_action: &settings.reports_abuse_action,
            reports_abuse_threshold: settings.reports_abuse_threshold,
            reports_abuse_window_days: settings.reports_abuse_window_days,
            tag_role_enabled: settings.tag_role_enabled,
            tag_role_id: settings.tag_role_id.as_deref(),
            scam_filter_enabled: settings.scam_filter_enabled,
            scam_filter_action: &settings.scam_filter_action,
            scam_filter_timeout_min: settings.scam_filter_timeout_min,
            scam_filter_custom_domains: settings
                .scam_filter_custom_domains
                .as_deref()
                .unwrap_or_default(),
            scam_filter_whitelist: settings
                .scam_filter_whitelist
                .as_deref()
                .unwrap_or_default(),
            scam_filter_alert_channel_id: settings.scam_filter_alert_channel_id.as_deref(),
            scam_image_filter_enabled: settings.scam_image_filter_enabled,
            scam_qr_filter_enabled: settings.scam_qr_filter_enabled,
            scam_qr_trusted_messages: settings.scam_qr_trusted_messages,
            scam_ocr_enabled: settings.scam_ocr_enabled,
            invite_guard_enabled: settings.invite_guard_enabled,
            invite_emergency_enabled: settings.invite_emergency_enabled,
            invite_require_unitary: settings.invite_require_unitary,
            invite_validation_enabled: settings.invite_validation_enabled,
            invite_spam_threshold: settings.invite_spam_threshold,
            invite_spam_window_sec: settings.invite_spam_window_sec,
            invite_alert_channel_id: settings.invite_alert_channel_id.as_deref(),
            invite_bypass_role_ids: settings
                .invite_bypass_role_ids
                .as_deref()
                .unwrap_or_default(),
            invite_auto_limit: settings.invite_auto_limit,
        }
    }
}
