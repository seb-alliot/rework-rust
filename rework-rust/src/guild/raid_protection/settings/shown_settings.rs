//! The settings as the page shows them.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use base_writing::format::iso_date;
use entities_protection::{member_report as report, raid_protection_config as settings};

/// How many reports wait, were handled or were dismissed.
pub(super) async fn report_stats(db: &ADb, data_id: &str) -> Result<Value, DbErr> {
    let counts: Vec<(String, i64)> = report::Entity::find()
        .select_only()
        .column(report::Column::Status)
        .column_as(report::Column::Id.count(), "count")
        .filter(report::Column::GuildId.eq(data_id))
        .group_by(report::Column::Status)
        .into_tuple()
        .all(db)
        .await?;
    let of = |status: &str| {
        counts
            .iter()
            .find(|(counted, _)| counted == status)
            .map_or(0, |(_, count)| *count)
    };
    Ok(json!({
        "pending": of("PENDING"),
        "resolved": of("RESOLVED"),
        "dismissed": of("DISMISSED"),
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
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
    pub role_persist_enabled: bool,
    pub role_persist_mode: &'a str,
    pub role_persist_role_ids: &'a [String],
    pub role_persist_max_days: i32,
    pub role_persist_staff: bool,
    pub other_invites_mode: &'a str,
    pub other_friend_invites: &'a str,
    pub other_forwards_mode: &'a str,
    pub other_tags_mode: &'a str,
    pub other_servers: &'a [String],
    pub other_sanction: &'a str,
    pub other_duration_min: Option<i32>,
    pub file_filter_mode: &'a str,
    pub file_groups: &'a [String],
    pub file_extensions: &'a [String],
    pub file_reject_corrupted: bool,
    pub file_sanction: &'a str,
    pub file_duration_min: Option<i32>,
    pub jail_role_id: Option<&'a str>,
    pub jail_channel_id: Option<&'a str>,
    pub jail_strip_roles: bool,
    pub discord_quarantine_sync_enabled: bool,
    pub jail_nickname_lock: bool,
    pub sanction_cleanup_types: &'a [String],
    pub sanction_cleanup_messages: bool,
    pub sanction_cleanup_invites: bool,
    pub vision_enabled: bool,
    pub vision_sanction: &'a str,
    pub vision_duration_min: Option<i32>,
    pub vision_review_channel_id: Option<&'a str>,
    pub vision_notify_member: bool,
    pub vision_uncertain_delete: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn settings_as_json(settings: &settings::Model) -> ShownSettings<'_> {
    ShownSettings {
        guild_id: &settings.guild_id,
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
        role_persist_enabled: settings.role_persist_enabled,
        role_persist_mode: &settings.role_persist_mode,
        role_persist_role_ids: settings
            .role_persist_role_ids
            .as_deref()
            .unwrap_or_default(),
        role_persist_max_days: settings.role_persist_max_days,
        role_persist_staff: settings.role_persist_staff,
        other_invites_mode: &settings.other_invites_mode,
        other_friend_invites: &settings.other_friend_invites,
        other_forwards_mode: &settings.other_forwards_mode,
        other_tags_mode: &settings.other_tags_mode,
        other_servers: settings.other_servers.as_deref().unwrap_or_default(),
        other_sanction: &settings.other_sanction,
        other_duration_min: settings.other_duration_min,
        file_filter_mode: &settings.file_filter_mode,
        file_groups: settings.file_groups.as_deref().unwrap_or_default(),
        file_extensions: settings.file_extensions.as_deref().unwrap_or_default(),
        file_reject_corrupted: settings.file_reject_corrupted,
        file_sanction: &settings.file_sanction,
        file_duration_min: settings.file_duration_min,
        jail_role_id: settings.jail_role_id.as_deref(),
        jail_channel_id: settings.jail_channel_id.as_deref(),
        jail_strip_roles: settings.jail_strip_roles,
        discord_quarantine_sync_enabled: settings.discord_quarantine_sync_enabled,
        jail_nickname_lock: settings.jail_nickname_lock,
        sanction_cleanup_types: settings
            .sanction_cleanup_types
            .as_deref()
            .unwrap_or_default(),
        sanction_cleanup_messages: settings.sanction_cleanup_messages,
        sanction_cleanup_invites: settings.sanction_cleanup_invites,
        vision_enabled: settings.vision_enabled,
        vision_sanction: &settings.vision_sanction,
        vision_duration_min: settings.vision_duration_min,
        vision_review_channel_id: settings.vision_review_channel_id.as_deref(),
        vision_notify_member: settings.vision_notify_member,
        vision_uncertain_delete: settings.vision_uncertain_delete,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
