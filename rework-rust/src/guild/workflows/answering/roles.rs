//! The roles an automatic answer gives and takes.
use runique::prelude::tracing;

use super::rules::RuleSettings;
use base_discord::{DiscordError, members::roles, server_content::server};
use base_writing::sent_values::Filled;
use guild_progression::levels::reward_roles::is_given_by_itself;

/// Gives and takes the roles of the rule; what fails is only logged.
pub async fn change(guild_id: &str, user_id: &str, rule: &RuleSettings) {
    if let Some(role_id) = chosen(&rule.role_id_to_add)
        && let Err(error) = give(guild_id, user_id, role_id).await
    {
        tracing::warn!(%error, guild_id, role_id, "rôle d'une réponse automatique non donné");
    }
    if let Some(role_id) = chosen(&rule.role_id_to_remove)
        && let Err(error) = roles::take(guild_id, user_id, role_id, "").await
    {
        tracing::warn!(%error, guild_id, role_id, "rôle d'une réponse automatique non retiré");
    }
}

fn chosen(role_id: &Option<String>) -> Option<&str> {
    role_id.filled()
}

/// Never a role that makes an administrator, whoever wrote the rule.
async fn give(guild_id: &str, user_id: &str, role_id: &str) -> Result<(), DiscordError> {
    let mut server = server::server(guild_id).await?;
    let is_known = (*server)
        .as_ref()
        .is_some_and(|server| server.roles.iter().any(|role| role.id == role_id));
    if !is_known {
        // It may have been created since.
        server = server::read_again(guild_id).await?;
    }
    let may_be_given = (*server)
        .as_ref()
        .is_some_and(|server| is_given_by_itself(server, role_id));
    if !may_be_given {
        return Err(DiscordError::Refused(403));
    }
    roles::give(guild_id, user_id, role_id, "").await
}
