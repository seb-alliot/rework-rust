//! Taking back the roles given for a time, looked at every minute: those of the automations,
//! and those of the quests and of the birthdays, even where the automations are off.
// Bot: temporaryRoles.ts, `expireTemporaryRoles`.
use runique::{chrono::TimeDelta, prelude::*};

use super::served_among;
use crate::listening::echoes::{Change, expect_role};
use base_database::db::now;
use base_discord::{DiscordError, members::roles, rights::reach::BotReach};
use discord_shared::{failures::Failed, language::said, servers::is_served_here};
use entities_automations::workflow_temporary_role::{ActiveModel, Column, Entity, Model};
use entities_support::guild_network_member as network_member;
use guild_core::language::spoken_on;

/// The others wait for the next minute.
const MOST_AT_ONCE: u64 = 100;
/// About four hours of them; the role then stays.
const MOST_ATTEMPTS: i32 = 10;
/// Before trying again, by attempt already made.
const BETWEEN_ATTEMPTS: TimeDelta = TimeDelta::minutes(5);
/// The role of a network's main server.
const PRIMARY: &str = "PRIMARY";

pub async fn take_back(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let guild_ids = search!(Entity => ExpiresAt lte now)
        .into_select()
        .select_only()
        .column(Column::GuildId)
        .distinct()
        .into_tuple::<String>()
        .all(db)
        .await?;
    let served = served_among(guild_ids).await;
    if served.is_empty() {
        return Ok(());
    }
    let due = search!(Entity => ExpiresAt lte now, GuildId in (served), asc ExpiresAt)
        .limit(MOST_AT_ONCE)
        .all(db)
        .await?;
    for grant in due {
        if let Err(error) = end(db, &grant).await {
            let grant_id = grant.id.as_str();
            tracing::error!(%error, grant_id, "retrait d'un rôle temporaire impossible");
        }
    }
    Ok(())
}

async fn end(db: &ADb, grant: &Model) -> Result<(), DbErr> {
    let servers = servers_using(db, &grant.guild_id).await?;
    let guild_id = match first_with_role(&servers, &grant.role_id).await {
        Ok(Some(guild_id)) => guild_id,
        // The role is gone: there is nothing left to take.
        Ok(None) => {
            forget(db, grant).await?;
            return Ok(());
        }
        Err(error) => return put_off(db, grant, &error).await,
    };
    if guild_id != grant.guild_id && is_kept_there(db, grant, guild_id).await? {
        forget(db, grant).await?;
        return Ok(());
    }

    let (user_id, role_id) = (grant.user_id.as_str(), grant.role_id.as_str());
    let lang = spoken_on(db, guild_id).await;
    // Heard as any other, « when this role is taken away, give it for ten minutes » would
    // start again at each end.
    let expected = expect_role(guild_id, user_id, role_id, Change::Removed, None);
    let reason = said(lang, "x6_wf_reason_temp_role_end");
    if let Err(error) = roles::take(guild_id, user_id, role_id, &reason).await {
        expected.forget();
        return match error {
            // The member, the role or the server is gone.
            DiscordError::Refused(404) => forget(db, grant).await.map(|_| ()),
            error => put_off(db, grant, &error).await,
        };
    }
    if forget(db, grant).await? {
        return Ok(());
    }

    // Either another bot did it, or the role was given for longer meanwhile: it is then
    // given back, as if it had never gone.
    let is_longer = search!(Entity => Id eq grant.id.as_str()).count(db).await? > 0;
    if !is_longer {
        return Ok(());
    }
    let expected = expect_role(guild_id, user_id, role_id, Change::Added, None);
    let reason = said(lang, "x6_wf_reason_temp_role_extended");
    if let Err(error) = roles::give(guild_id, user_id, role_id, &reason).await {
        expected.forget();
        tracing::warn!(%error, guild_id, user_id, role_id, "rôle temporaire prolongé mais non rendu");
    }
    Ok(())
}

/// `guild_id`, then the servers of the network it leads: the TypeScript bot writes under it
/// the roles given on any of them.
async fn servers_using(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    use network_member::{Column, Entity};

    let led = search!(Entity => GuildId eq guild_id, Role eq PRIMARY)
        .into_select()
        .select_only()
        .column(Column::NetworkId)
        .into_tuple::<String>()
        .all(db)
        .await?;
    let mut servers = vec![guild_id.to_string()];
    if led.is_empty() {
        return Ok(servers);
    }
    let joined = search!(Entity => NetworkId in (led), Role ne PRIMARY)
        .into_select()
        .select_only()
        .column(Column::GuildId)
        .into_tuple::<String>()
        .all(db)
        .await?;
    servers.extend(joined.into_iter().filter(|id| is_served_here(id)));
    Ok(servers)
}

async fn first_with_role<'a>(
    servers: &'a [String],
    role_id: &str,
) -> Result<Option<&'a str>, DiscordError> {
    for guild_id in servers {
        match BotReach::with_roles(guild_id, &[role_id]).await {
            Ok(reach) if reach.knows(role_id) => return Ok(Some(guild_id)),
            // The bot isn't there.
            Ok(_) | Err(DiscordError::Refused(404)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

/// Whether the same role has its own line under `guild_id`, where it is really given: that
/// one says when it ends.
async fn is_kept_there(db: &ADb, grant: &Model, guild_id: &str) -> Result<bool, DbErr> {
    let (user_id, role_id) = (grant.user_id.as_str(), grant.role_id.as_str());
    let same = search!(Entity => GuildId eq guild_id, UserId eq user_id, RoleId eq role_id);
    Ok(same.count(db).await? > 0)
}

/// Whether the line was erased: not when its end changed since it was read.
async fn forget(db: &ADb, grant: &Model) -> Result<bool, DbErr> {
    let erased = Entity::delete_many()
        .filter(Column::Id.eq(grant.id.as_str()))
        .filter(Column::ExpiresAt.eq(grant.expires_at))
        .exec(db)
        .await?;
    Ok(erased.rows_affected > 0)
}

/// Tries again later, or gives up.
async fn put_off(db: &ADb, grant: &Model, error: &DiscordError) -> Result<(), DbErr> {
    let attempts = grant.attempts + 1;
    if attempts >= MOST_ATTEMPTS {
        let (guild_id, user_id, role_id) = (&grant.guild_id, &grant.user_id, &grant.role_id);
        tracing::warn!(%error, guild_id, user_id, role_id, attempts, "rôle temporaire jamais retiré, abandon");
        forget(db, grant).await?;
        return Ok(());
    }
    Entity::update_many()
        .set(ActiveModel {
            attempts: Set(attempts),
            expires_at: Set(now() + BETWEEN_ATTEMPTS * attempts),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::Id.eq(grant.id.as_str()))
        .filter(Column::ExpiresAt.eq(grant.expires_at))
        .exec(db)
        .await?;
    Ok(())
}
