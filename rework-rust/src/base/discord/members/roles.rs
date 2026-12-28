//! The roles of a member.
use reqwest::Method;
use runique::prelude::Serialize;

use super::{allowed, path_of, present};
use crate::{
    DiscordError,
    requests::{
        api::{change, change_at, remove},
        checked_id,
    },
    rights::reach::BotReach,
};

/// Gives the role; nothing changes for who has it already.
pub async fn give(
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = role_path(guild_id, user_id, role_id).await?;
    Ok(change_at(Method::PUT, &path, reason).await?)
}

pub async fn take(
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    remove(&role_path(guild_id, user_id, role_id).await?, reason).await
}

/// Gives and takes several roles in one go; the member's others stay. Refused as
/// a whole when the bot can't change one of them.
pub async fn give_and_take(
    guild_id: &str,
    user_id: &str,
    given: &[&str],
    taken: &[&str],
    reason: &str,
) -> Result<(), DiscordError> {
    let member = present(guild_id, user_id).await?;
    let kept = member.role_ids().filter(|id| !taken.contains(id));
    let mut roles: Vec<&str> = kept.collect();
    for role_id in given {
        if !roles.contains(role_id) {
            roles.push(role_id);
        }
    }
    set_all(guild_id, user_id, &roles, reason).await
}

/// Leaves the member with these roles only.
pub async fn set_all(
    guild_id: &str,
    user_id: &str,
    role_ids: &[&str],
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Roles<'a> {
        roles: &'a [&'a str],
    }

    let path = path_of(guild_id, user_id)?;
    let member = present(guild_id, user_id).await?;
    let given = role_ids.iter().copied().filter(|id| !member.has_role(id));
    let taken = member.role_ids().filter(|id| !role_ids.contains(id));
    let changed: Vec<&str> = given.chain(taken).collect();
    if changed.is_empty() {
        return Ok(());
    }
    let reach = BotReach::with_roles(guild_id, &changed).await?;
    allowed(changed.iter().all(|id| reach.may_give(id)))?;
    change(Method::PATCH, &path, &Roles { roles: role_ids }, reason).await?;
    Ok(())
}

/// The address of a role of the member, once the bot may change it.
async fn role_path(guild_id: &str, user_id: &str, role_id: &str) -> Result<String, DiscordError> {
    let member = path_of(guild_id, user_id)?;
    let role_id = checked_id(role_id)?;
    let reach = BotReach::with_roles(guild_id, &[role_id]).await?;
    allowed(reach.may_give(role_id))?;
    Ok(format!("{member}/roles/{role_id}"))
}
