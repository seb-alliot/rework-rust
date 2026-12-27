//! The settings of a section of the dashboard, with who may do what in it.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};

use base_writing::format::IsoDate;
use entities_settings::{
    dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, notification_target as target,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSettings<'a> {
    id: &'a str,
    guild_id: &'a str,
    feature_key: &'a str,
    feature_name: &'a str,
    enabled: bool,
    channel_id: Option<&'a str>,
    secondary_channel_id: Option<&'a str>,
    required_role_id: Option<&'a str>,
    notification_role_id: Option<&'a str>,
    notify_via_discord_channel: bool,
    #[serde(rename = "notifyViaDM")]
    notify_via_dm: bool,
    notify_only_staff_roles: bool,
    logging_enabled: bool,
    user_activity_tracking: bool,
    metadata: Option<&'a Value>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a settings::Model> for SectionSettings<'a> {
    fn from(settings: &'a settings::Model) -> Self {
        Self {
            id: &settings.id,
            guild_id: &settings.guild_id,
            feature_key: &settings.feature_key,
            feature_name: &settings.feature_name,
            enabled: settings.enabled,
            channel_id: settings.channel_id.as_deref(),
            secondary_channel_id: settings.secondary_channel_id.as_deref(),
            required_role_id: settings.required_role_id.as_deref(),
            notification_role_id: settings.notification_role_id.as_deref(),
            notify_via_discord_channel: settings.notify_via_discord_channel,
            notify_via_dm: settings.notify_via_dm,
            notify_only_staff_roles: settings.notify_only_staff_roles,
            logging_enabled: settings.logging_enabled,
            user_activity_tracking: settings.user_activity_tracking,
            metadata: settings.metadata.as_ref(),
            created_at: IsoDate(settings.created_at),
            updated_at: IsoDate(settings.updated_at),
        }
    }
}

pub fn settings(settings: &settings::Model) -> Value {
    json!(SectionSettings::from(settings))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelRule<'a> {
    id: &'a str,
    guild_id: &'a str,
    #[serde(rename = "featureConfigId")]
    feature_id: &'a str,
    staff_role_level: i32,
    can_view: bool,
    can_moderate: bool,
    can_configure: bool,
    can_delete: bool,
    metadata: Option<&'a Value>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a level_rule::Model> for LevelRule<'a> {
    fn from(rule: &'a level_rule::Model) -> Self {
        Self {
            id: &rule.id,
            guild_id: &rule.guild_id,
            feature_id: &rule.feature_id,
            staff_role_level: rule.staff_role_level,
            can_view: rule.can_view,
            can_moderate: rule.can_moderate,
            can_configure: rule.can_configure,
            can_delete: rule.can_delete,
            metadata: rule.metadata.as_ref(),
            created_at: IsoDate(rule.created_at),
            updated_at: IsoDate(rule.updated_at),
        }
    }
}

pub fn level_rule(rule: &level_rule::Model) -> Value {
    json!(LevelRule::from(rule))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleRule<'a> {
    id: &'a str,
    guild_id: &'a str,
    #[serde(rename = "featureConfigId")]
    feature_id: &'a str,
    role_id: &'a str,
    can_view: bool,
    can_moderate: bool,
    can_configure: bool,
    can_delete: bool,
    metadata: Option<&'a Value>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a role_rule::Model> for RoleRule<'a> {
    fn from(rule: &'a role_rule::Model) -> Self {
        Self {
            id: &rule.id,
            guild_id: &rule.guild_id,
            feature_id: &rule.feature_id,
            role_id: &rule.role_id,
            can_view: rule.can_view,
            can_moderate: rule.can_moderate,
            can_configure: rule.can_configure,
            can_delete: rule.can_delete,
            metadata: rule.metadata.as_ref(),
            created_at: IsoDate(rule.created_at),
            updated_at: IsoDate(rule.updated_at),
        }
    }
}

pub fn role_rule(rule: &role_rule::Model) -> Value {
    json!(RoleRule::from(rule))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationTarget<'a> {
    id: &'a str,
    guild_id: &'a str,
    #[serde(rename = "featureConfigId")]
    feature_id: &'a str,
    target_type: &'static str,
    target_id: Option<&'a str>,
    enabled: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a target::Model> for NotificationTarget<'a> {
    fn from(target: &'a target::Model) -> Self {
        Self {
            id: &target.id,
            guild_id: &target.guild_id,
            feature_id: &target.feature_id,
            target_type: target.target_type.db_value(),
            target_id: target.target_id.as_deref(),
            enabled: target.enabled,
            created_at: IsoDate(target.created_at),
            updated_at: IsoDate(target.updated_at),
        }
    }
}

pub fn notification_target(target: &target::Model) -> Value {
    json!(NotificationTarget::from(target))
}
