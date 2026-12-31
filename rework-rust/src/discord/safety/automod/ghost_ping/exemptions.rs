//! Who may remove a mention: the administrators, the staff, and those the server lets
//! through its filters.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use super::{recent_mentions::Mentioning, settings::Settings};

use base_database::server_part::ServerPart;
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Server},
};
use discord_shared::checks::failures::Failed;
use entities_servers::guild;
use guild_automod::rule_simulation::is_covered;
use guild_core::user::access::staffed;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct StaffRoles {
    base_staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
    test_staff_role_id: Option<String>,
}

/// Who left the server since is let go too.
pub async fn is_exempt(
    db: &ADb,
    server: &Server,
    message: &Mentioning,
    settings: &Settings,
) -> Result<bool, Failed> {
    let (guild_id, author_id) = (server.id(), message.author_id.as_str());
    let free_channels = settings.bypass_channels.as_deref().unwrap_or_default();
    if is_covered(server, &message.channel_id, free_channels) {
        return Ok(true);
    }
    let member = server::member(guild_id, author_id).await?;
    let Some(member) = (*member).as_ref() else {
        return Ok(true);
    };
    let free_roles = settings.bypass_roles.as_deref().unwrap_or_default();
    if server.grants(member, ADMINISTRATOR) || free_roles.iter().any(|id| member.has_role(id)) {
        return Ok(true);
    }
    let roles = StaffRoles::of_server(db, guild_id).await?;
    let of_staff = roles.is_some_and(|roles| {
        let roles = [
            roles.base_staff_role_id,
            roles.moderator_role_id,
            roles.test_staff_role_id,
        ];
        roles.iter().flatten().any(|id| member.has_role(id))
    });
    Ok(of_staff || !staffed(db, author_id, &[guild_id]).await?.is_empty())
}
