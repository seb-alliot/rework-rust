//! The roles the levels give.
use runique::prelude::*;

use super::LevelSettings;
use base_discord::{
    members::roles,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member, Server},
};
use entities_progression::level_role_reward::{Column, Entity};

/// The role a level gives.
pub struct RewardRole {
    pub level: i64,
    pub role_id: String,
}

/// The roles of a server, from the lowest level to the highest.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Vec<RewardRole>, DbErr> {
    let rewards: Vec<(i32, String)> = search!(Entity => GuildId eq guild_id, asc Level)
        .into_select()
        .select_only()
        .columns([Column::Level, Column::RoleId])
        .into_tuple()
        .all(db)
        .await?;
    Ok(rewards
        .into_iter()
        .map(|(level, role_id)| RewardRole {
            level: i64::from(level),
            role_id,
        })
        .collect())
}

/// The roles a member of `level` has: all those they reached, or the last one
/// alone.
pub fn roles_at(rewards: &[RewardRole], stacks: bool, level: i64) -> Vec<&str> {
    let reached = rewards.iter().filter(|reward| reward.level <= level);
    let mut reached: Vec<&str> = reached.map(|reward| reward.role_id.as_str()).collect();
    if !stacks && reached.len() > 1 {
        reached.drain(..reached.len() - 1);
    }
    reached
}

/// Whether who has the roles `known` has those of `level`, and no other the levels give.
fn suit(known: &[String], rewards: &[RewardRole], stacks: bool, level: i64) -> bool {
    let kept = roles_at(rewards, stacks, level);
    rewards.iter().all(|reward| {
        let role_id = reward.role_id.as_str();
        known.iter().any(|id| id == role_id) == kept.contains(&role_id)
    })
}

/// A role the bot gives by itself: never the one everybody has, nor one that
/// makes an administrator.
pub fn is_given_by_itself(server: &Server, role_id: &str) -> bool {
    server
        .roles
        .iter()
        .any(|role| role.id == role_id && !server.is_everyone(role) && !role.grants(ADMINISTRATOR))
}

/// Leaves the member with the roles of `level` among those the levels give.
/// Nothing is asked of Discord when they have them already; what it refuses is
/// only logged.
pub async fn set_for_level(
    guild_id: &str,
    member: &Member,
    rewards: &[RewardRole],
    stacks: bool,
    level: i64,
) {
    let kept = roles_at(rewards, stacks, level);
    let managed: Vec<&str> = rewards
        .iter()
        .map(|reward| reward.role_id.as_str())
        .collect();
    set(guild_id, member, &kept, &managed).await;
}

/// Leaves the member with `kept` among the roles `managed`.
pub async fn set(guild_id: &str, member: &Member, kept: &[&str], managed: &[&str]) {
    let user_id = member.id();
    let taken: Vec<&str> = managed
        .iter()
        .copied()
        .filter(|role_id| !kept.contains(role_id) && member.has_role(role_id))
        .collect();
    let mut given: Vec<&str> = kept
        .iter()
        .copied()
        .filter(|role_id| !member.has_role(role_id))
        .collect();
    if !given.is_empty() {
        match server::server(guild_id).await {
            Ok(server) => given.retain(|role_id| {
                server
                    .as_ref()
                    .as_ref()
                    .is_some_and(|server| is_given_by_itself(server, role_id))
            }),
            Err(error) => {
                tracing::warn!(%error, guild_id, "rôles du serveur illisibles");
                given.clear();
            }
        }
    }
    // Apart: a role the bot can't give must not leave the others in place.
    if !taken.is_empty()
        && let Err(error) = roles::give_and_take(guild_id, user_id, &[], &taken, "").await
    {
        tracing::warn!(%error, guild_id, user_id, "rôles de niveau non retirés");
    }
    if !given.is_empty()
        && let Err(error) = roles::give_and_take(guild_id, user_id, &given, &[], "").await
    {
        tracing::warn!(%error, guild_id, user_id, "rôles de niveau non donnés");
    }
}

/// [`set_for_level`] for a member known by their identifier; nothing for who
/// left the server. With the roles they are known to have, Discord is only asked when
/// these don't suit the level.
async fn follow_level(
    db: &ADb,
    guild_id: &str,
    (user_id, known): (&str, Option<&[String]>),
    stacks: bool,
    level: i64,
) -> Result<(), DbErr> {
    let rewards = of_server(db, guild_id).await?;
    if rewards.is_empty() || known.is_some_and(|known| suit(known, &rewards, stacks, level)) {
        return Ok(());
    }
    match server::member(guild_id, user_id).await {
        Ok(member) => {
            if let Some(member) = member.as_ref() {
                set_for_level(guild_id, member, &rewards, stacks, level).await;
            }
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre illisible, rôles de niveau inchangés");
        }
    }
    Ok(())
}

/// The same for who has nothing to answer: a refusal goes to the log.
pub(super) async fn follow_level_or_log(
    db: &ADb,
    guild_id: &str,
    (user_id, known): (&str, Option<&[String]>),
    settings: &LevelSettings,
    level: i64,
) {
    let followed = follow_level(db, guild_id, (user_id, known), settings.stacks_roles, level).await;
    if let Err(error) = followed {
        tracing::warn!(%error, guild_id, user_id, "rôles de niveau non mis à jour");
    }
}
