//! What is kept of the roles, what is refused of other servers and of files, and the sanctions.
use runique::prelude::Serialize;

use entities_protection::raid_protection_config as settings;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused<'a> {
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
}

impl<'a> Refused<'a> {
    pub(super) fn of(settings: &'a settings::Model) -> Self {
        Self {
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
        }
    }
}
