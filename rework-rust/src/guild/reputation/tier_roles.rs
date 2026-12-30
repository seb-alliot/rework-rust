//! The roles a number of points brings, given when a tier is reached and taken when it is
//! lost. Nothing is said here in the channel of the announcements.
use runique::{prelude::*, translation::Lang};

use base_discord::{
    DiscordError,
    members::roles,
    rights::{permissions::ADMINISTRATOR, reach::BotReach},
    server_content::server::{self, Member},
};
use entities_progression::reputation_tier::{Column, Entity};
use guild_core::language;

/// The tiers of a server, from the lowest.
pub(super) type Tiers = Vec<(i32, String)>;

pub(super) async fn tiers_of(db: &ADb, data_id: &str) -> Result<Tiers, DbErr> {
    search!(Entity => GuildId eq data_id, asc Threshold)
        .into_select()
        .select_only()
        .columns([Column::Threshold, Column::RoleId])
        .into_tuple()
        .all(db)
        .await
}

/// The member of `guild_id` now has `after` points instead of `before`: gives the roles
/// of the tiers reached, or takes back those lost. The points are already written: what
/// Discord refuses is only told to the log.
pub(super) async fn follow(
    db: &ADb,
    guild_id: &str,
    tiers: &[(i32, String)],
    user_id: &str,
    points: (i64, i64),
) {
    if let Err(error) = try_to_follow(db, guild_id, tiers, user_id, points).await {
        tracing::warn!(%error, user_id, "paliers de réputation non mis à jour");
    }
}

async fn try_to_follow(
    db: &ADb,
    guild_id: &str,
    tiers: &[(i32, String)],
    user_id: &str,
    (before, after): (i64, i64),
) -> Result<(), DiscordError> {
    let gains = after > before;
    let mut tiers_concerned = tiers
        .iter()
        .map(|(threshold, _)| i64::from(*threshold) <= after);
    if !tiers_concerned.any(|is_reached| is_reached == gains) {
        return Ok(());
    }
    let reason = reason_in(language::spoken_on(db, guild_id).await);
    if gains {
        give_reached(guild_id, tiers, user_id, after, &reason).await?;
        Ok(())
    } else {
        take_lost(guild_id, tiers, user_id, after, &reason).await
    }
}

/// What the journal of Discord says of a role given or taken.
pub(super) fn reason_in(lang: Lang) -> String {
    lang.get("bot.b2_rep_tier_audit_reason").into_owned()
}

/// Gives the member the roles of all the tiers `total` reaches, whatever counts it; the
/// tiers whose role they didn't have and got, from the lowest when `tiers` are.
///
/// One role at a time: one that Discord refuses doesn't keep the others back. A role that
/// makes an administrator is never given by itself.
pub async fn give_reached<'a>(
    guild_id: &str,
    tiers: &'a [(i32, String)],
    user_id: &str,
    total: i64,
    reason: &str,
) -> Result<Vec<&'a (i32, String)>, DiscordError> {
    let reached = tiers
        .iter()
        .filter(|(threshold, _)| i64::from(*threshold) <= total);
    let reached: Vec<_> = reached.collect();
    if reached.is_empty() {
        return Ok(Vec::new());
    }
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        return Ok(Vec::new());
    };
    let reach = BotReach::on(guild_id).await?;
    let known = server::server(guild_id).await?;
    let makes_admin = |role_id: &str| {
        let mut roles = known.iter().flat_map(|server| &server.roles);
        roles.any(|role| role.id == role_id && role.grants(ADMINISTRATOR))
    };
    let mut given = Vec::new();
    for tier in reached {
        let role_id = tier.1.as_str();
        if !reach.may_give(role_id) || makes_admin(role_id) {
            tracing::warn!(guild_id, role_id, "rôle de palier impossible à donner");
        } else if !member.has_role(role_id) {
            match roles::give(guild_id, member.id(), role_id, reason).await {
                Ok(()) => given.push(tier),
                Err(error) => {
                    tracing::warn!(%error, guild_id, role_id, "rôle de palier non donné");
                }
            }
        }
    }
    Ok(given)
}

async fn take(
    guild_id: &str,
    member: &Member,
    role_ids: &[&str],
    reason: &str,
) -> Result<(), DiscordError> {
    let held = role_ids.iter().filter(|role_id| member.has_role(role_id));
    let held: Vec<_> = held.collect();
    if held.is_empty() {
        return Ok(());
    }
    let reach = BotReach::on(guild_id).await?;
    for role_id in held {
        if reach.may_give(role_id)
            && let Err(error) = roles::take(guild_id, member.id(), role_id, reason).await
        {
            tracing::warn!(%error, guild_id, role_id, "rôle de palier non retiré");
        }
    }
    Ok(())
}

/// Takes back from the member the roles of the tiers above `total`, whatever counts it.
pub async fn take_lost(
    guild_id: &str,
    tiers: &[(i32, String)],
    user_id: &str,
    total: i64,
    reason: &str,
) -> Result<(), DiscordError> {
    let lost = tiers
        .iter()
        .filter(|(threshold, _)| i64::from(*threshold) > total);
    let lost: Vec<&str> = lost.map(|(_, role_id)| role_id.as_str()).collect();
    if lost.is_empty() {
        return Ok(());
    }
    match server::ask_member(guild_id, user_id).await? {
        Some(member) => take(guild_id, &member, &lost, reason).await,
        None => Ok(()),
    }
}

/// Takes the roles of every tier back from `user_ids`, who have no point left.
pub(super) async fn take_all(
    db: &ADb,
    guild_id: &str,
    tiers: &[(i32, String)],
    user_ids: &HashSet<String>,
) -> Result<(), DiscordError> {
    if tiers.is_empty() || user_ids.is_empty() {
        return Ok(());
    }
    let role_ids: Vec<&str> = tiers.iter().map(|(_, role_id)| role_id.as_str()).collect();
    let reason = reason_in(language::spoken_on(db, guild_id).await);
    let members = server::ask_members(guild_id).await?;
    for member in members
        .iter()
        .filter(|member| user_ids.contains(member.id()))
    {
        take(guild_id, member, &role_ids, &reason).await?;
    }
    Ok(())
}
