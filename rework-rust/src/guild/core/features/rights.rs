//! What a member may do in each section.
use runique::{prelude::*, utils::aliases::ADb};

use super::Feature;
use crate::{access::Access, modules, network::data_server};
use base::discord::server_content::server::{Member, Server};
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
        search!(role_rule::Entity => GuildId eq guild_id).all(db),
        search!(user_grant::Entity => GuildId eq data_id, UserId eq user_id).all(db),
    )?;
    let role = |id: &str| server?.roles.iter().find(|role| role.id == id);
    let holds = |id: &str| {
        let (Some(server), Some(member)) = (server, member) else {
            return false;
        };
        role(id).is_some_and(|role| server.is_everyone(role) || member.has_role(id))
    };

    let mut rights: RightsMap = features
        .map(|feature| {
            // The dashboard shows no rule on a bot's role or a deleted one:
            // nobody could remove it. Without the server, all are kept.
            let mut rules = rules
                .iter()
                .filter(|rule| rule.feature_id == feature.id)
                .filter(|rule| {
                    server.is_none() || role(&rule.role_id).is_some_and(|role| !role.managed)
                })
                .peekable();
            let rights = if rules.peek().is_none() {
                Rights {
                    can_view: true,
                    can_moderate: access.can_moderate()
                        && MODERATED.contains(&feature.key.as_str()),
                    ..Rights::default()
                }
            } else {
                rules
                    .filter(|rule| holds(&rule.role_id))
                    .fold(Rights::default(), |all, rule| Rights {
                        can_view: all.can_view || rule.can_view,
                        can_moderate: all.can_moderate || rule.can_moderate,
                        can_configure: all.can_configure || rule.can_configure,
                        can_delete: all.can_delete || rule.can_delete,
                    })
            };
            (feature.key.clone(), rights)
        })
        .collect();

    // Granted to the member in person: it adds to their roles' rights.
    for grant in grants {
        if let Some(rights) = rights.get_mut(&grant.feature_key) {
            rights.can_view |= grant.can_view;
            rights.can_moderate |= grant.can_moderate;
        }
    }
    Ok(rights)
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
