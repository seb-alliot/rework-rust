//! What a member may do in each section.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::Feature;
use crate::{access::Access, modules, network::data_server};
use base_discord::server_content::server::{Member, Role, Server};
use entities_settings::{
    dashboard_feature_role_access as role_rule, dashboard_feature_user_access as user_grant,
};

/// Where moderating is open to a moderator, without any rule on the section.
const MODERATED: [&str; 20] = [
    // Moderation.
    "content",
    "members",
    "sanctions",
    "ban_appeals",
    "double_accounts",
    "logs",
    "activity",
    "auto_thread",
    // Staff.
    "recruitment",
    "staff_directory",
    "staff_roles",
    "tutoring",
    "meetings",
    "absences",
    "polls",
    "doing_lists",
    "discipline",
    "events",
    "custom_forms",
    "evaluations",
];

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    pub can_view: bool,
    pub can_moderate: bool,
    pub can_configure: bool,
    pub can_delete: bool,
}

impl Rights {
    const ALL: Self = Self {
        can_view: true,
        can_moderate: true,
        can_configure: true,
        can_delete: true,
    };
}

/// What a role may do in a section.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "role_rule::Entity")]
struct RoleRule {
    feature_id: String,
    role_id: String,
    can_view: bool,
    can_moderate: bool,
    can_configure: bool,
    can_delete: bool,
}

pub type RightsMap = HashMap<String, Rights>;

/// The member's rights in each section. A section with rules on roles follows
/// them; without any, it follows the member's access to the dashboard.
pub async fn of_member(
    db: &ADb,
    guild_id: &str,
    access: Access,
    user_id: &str,
    server: Option<&Server>,
    member: Option<&Member>,
    features: &[Feature],
) -> Result<RightsMap, DbErr> {
    let features = features
        .iter()
        .filter(|feature| !modules::is_restricted(&feature.key));
    if access.can_manage_settings() {
        return Ok(features
            .map(|feature| (feature.key.clone(), Rights::ALL))
            .collect());
    }

    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();
    let (rules, grants) = tokio::try_join!(
        role_rule::Entity::find()
            .filter(role_rule::Column::GuildId.eq(guild_id))
            .into_partial_model::<RoleRule>()
            .all(db),
        user_grant::Entity::find()
            .select_only()
            .columns([
                user_grant::Column::FeatureKey,
                user_grant::Column::CanView,
                user_grant::Column::CanModerate,
            ])
            .filter(user_grant::Column::GuildId.eq(data_id))
            .filter(user_grant::Column::UserId.eq(user_id))
            .into_tuple::<(String, bool, bool)>()
            .all(db),
    )?;
    let by_section = rights_by_section(&rules, server, member);

    let mut rights: RightsMap = features
        .map(|feature| {
            let ruled = by_section.get(feature.id.as_str()).copied();
            let rights = ruled.unwrap_or_else(|| Rights {
                can_view: true,
                can_moderate: access.can_moderate() && MODERATED.contains(&feature.key.as_str()),
                ..Rights::default()
            });
            (feature.key.clone(), rights)
        })
        .collect();

    // Granted to the member in person: it adds to their roles' rights.
    for (key, can_view, can_moderate) in grants {
        if let Some(rights) = rights.get_mut(&key) {
            rights.can_view |= can_view;
            rights.can_moderate |= can_moderate;
        }
    }
    Ok(rights)
}

/// What the member's roles open, for each section that has a rule. The dashboard
/// shows no rule on a bot's role or a deleted one: nobody could remove it, it
/// doesn't count. Without the server, all count and no role is known.
fn rights_by_section<'a>(
    rules: &'a [RoleRule],
    server: Option<&Server>,
    member: Option<&Member>,
) -> HashMap<&'a str, Rights> {
    let roles: HashMap<&str, &Role> = server
        .into_iter()
        .flat_map(|server| &server.roles)
        .map(|role| (role.id.as_str(), role))
        .collect();
    let mut by_section: HashMap<&str, Rights> = HashMap::new();
    for rule in rules {
        let role = roles.get(rule.role_id.as_str()).copied();
        if server.is_some() && role.is_none_or(|role| role.managed) {
            continue;
        }
        let rights = by_section.entry(&rule.feature_id).or_default();
        let is_held = server
            .zip(member)
            .zip(role)
            .is_some_and(|((server, member), role)| {
                server.is_everyone(role) || member.has_role(&role.id)
            });
        if is_held {
            rights.can_view |= rule.can_view;
            rights.can_moderate |= rule.can_moderate;
            rights.can_configure |= rule.can_configure;
            rights.can_delete |= rule.can_delete;
        }
    }
    by_section
}

/// The reviews left on tickets: open to whoever sees the channel they are
/// posted in.
pub fn ticket_reviews(
    channel_id: Option<&str>,
    server: Option<&Server>,
    member: Option<&Member>,
) -> Rights {
    let can_view = match (channel_id, server, member) {
        (Some(channel_id), Some(server), Some(member)) => server.shows(channel_id, member),
        _ => false,
    };
    Rights {
        can_view,
        ..Rights::default()
    }
}
