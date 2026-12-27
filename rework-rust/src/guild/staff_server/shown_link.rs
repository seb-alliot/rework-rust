//! The rows of a link as the dashboard reads them.
use runique::prelude::Serialize;

use base_writing::format::IsoDate;
use entities_team::{
    staff_hierarchy as hierarchy, staff_server_link as link, staff_server_role_mapping as mapping,
};

/// The columns of a link.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLink<'a> {
    id: &'a str,
    main_guild_id: &'a str,
    staff_guild_id: &'a str,
    sync_mode: &'static str,
    hierarchy_id: Option<&'a str>,
    simple_staff_role_id: Option<&'a str>,
    main_log_channel_id: Option<&'a str>,
    staff_log_channel_id: Option<&'a str>,
    modlog_mirror_channel_id: Option<&'a str>,
    sanction_report_channel_id: Option<&'a str>,
    internal_report_channel_id: Option<&'a str>,
    recruitment_alert_channel_id: Option<&'a str>,
    recruitment_on_staff_server: bool,
    separate_staff_pages: bool,
    staff_recruitment_category_id: Option<&'a str>,
    onboarding_invite_enabled: bool,
    onboarding_invite_channel_id: Option<&'a str>,
    offboarding_alert_channel_id: Option<&'a str>,
    enabled: bool,
    created_by_user_id: &'a str,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a link::Model> for ShownLink<'a> {
    fn from(link: &'a link::Model) -> Self {
        Self {
            id: &link.id,
            main_guild_id: &link.main_guild_id,
            staff_guild_id: &link.staff_guild_id,
            sync_mode: link.sync_mode.db_value(),
            hierarchy_id: link.hierarchy_id.as_deref(),
            simple_staff_role_id: link.simple_staff_role_id.as_deref(),
            main_log_channel_id: link.main_log_channel_id.as_deref(),
            staff_log_channel_id: link.staff_log_channel_id.as_deref(),
            modlog_mirror_channel_id: link.modlog_mirror_channel_id.as_deref(),
            sanction_report_channel_id: link.sanction_report_channel_id.as_deref(),
            internal_report_channel_id: link.internal_report_channel_id.as_deref(),
            recruitment_alert_channel_id: link.recruitment_alert_channel_id.as_deref(),
            recruitment_on_staff_server: link.recruitment_on_staff_server,
            separate_staff_pages: link.separate_staff_pages,
            staff_recruitment_category_id: link.staff_recruitment_category_id.as_deref(),
            onboarding_invite_enabled: link.onboarding_invite_enabled,
            onboarding_invite_channel_id: link.onboarding_invite_channel_id.as_deref(),
            offboarding_alert_channel_id: link.offboarding_alert_channel_id.as_deref(),
            enabled: link.enabled,
            created_by_user_id: &link.created_by_user_id,
            created_at: IsoDate(link.created_at),
            updated_at: IsoDate(link.updated_at),
        }
    }
}

/// Which role of the staff's server stands for which of the community's.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMapping<'a> {
    id: &'a str,
    #[serde(rename = "staffServerLinkId")]
    link_id: &'a str,
    staff_role_id: Option<&'a str>,
    main_discord_role_id: Option<&'a str>,
    staff_discord_role_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a mapping::Model> for ShownMapping<'a> {
    fn from(mapping: &'a mapping::Model) -> Self {
        Self {
            id: &mapping.id,
            link_id: &mapping.link_id,
            staff_role_id: mapping.staff_role_id.as_deref(),
            main_discord_role_id: mapping.main_discord_role_id.as_deref(),
            staff_discord_role_id: mapping.staff_discord_role_id.as_deref(),
            created_at: IsoDate(mapping.created_at),
            updated_at: IsoDate(mapping.updated_at),
        }
    }
}

/// The hierarchy a link is about.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownHierarchy<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    color: Option<&'a str>,
    icon: Option<&'a str>,
    sort_order: i32,
    parent_hierarchy_id: Option<&'a str>,
    responsable_user_id: Option<&'a str>,
    discord_role_id: Option<&'a str>,
    pole_role_id: Option<&'a str>,
    separator_role_id: Option<&'a str>,
    separator_style: Option<&'a str>,
    is_staff: bool,
    enabled: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a hierarchy::Model> for ShownHierarchy<'a> {
    fn from(hierarchy: &'a hierarchy::Model) -> Self {
        Self {
            id: &hierarchy.id,
            guild_id: &hierarchy.guild_id,
            name: &hierarchy.name,
            description: hierarchy.description.as_deref(),
            color: hierarchy.color.as_deref(),
            icon: hierarchy.icon.as_deref(),
            sort_order: hierarchy.sort_order,
            parent_hierarchy_id: hierarchy.parent_hierarchy_id.as_deref(),
            responsable_user_id: hierarchy.responsable_user_id.as_deref(),
            discord_role_id: hierarchy.discord_role_id.as_deref(),
            pole_role_id: hierarchy.pole_role_id.as_deref(),
            separator_role_id: hierarchy.separator_role_id.as_deref(),
            separator_style: hierarchy.separator_style.as_deref(),
            is_staff: hierarchy.is_staff,
            enabled: hierarchy.enabled,
            created_at: IsoDate(hierarchy.created_at),
            updated_at: IsoDate(hierarchy.updated_at),
        }
    }
}
