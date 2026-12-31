//! A role the bot gives by itself, without the staff: the reward of a quest, a
//! birthday. For a time, its end is written first and the bot takes the role
//! back once it is past.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use sea_query::OnConflict;

use crate::levels::reward_roles::is_given_by_itself;
use base_database::db::now;
use base_discord::{DiscordError, members::roles, rights::reach::BotReach, server_content::server};
use entities_automations::workflow_temporary_role::{ActiveModel, Column, Entity};

/// Why a role wasn't given.
#[derive(Debug)]
pub enum NotGiven {
    Database(DbErr),
    Discord(DiscordError),
    /// The role makes an administrator, or is the one everybody has.
    Administrator,
    /// The member left.
    Gone,
}

/// What became of a role given for a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    Added,
    /// The member had it from here already: its end may only have moved further.
    Kept,
    /// Somebody else gave it to them: nothing was written.
    BySomeoneElse,
}

#[derive(Clone, Copy)]
struct Gift<'a> {
    guild_id: &'a str,
    user_id: &'a str,
    role_id: &'a str,
}

impl std::fmt::Display for NotGiven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => error.fmt(f),
            Self::Discord(error) => error.fmt(f),
            Self::Administrator => f.write_str("rôle non attribuable automatiquement"),
            Self::Gone => f.write_str("membre introuvable sur le serveur"),
        }
    }
}

impl From<DbErr> for NotGiven {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

impl From<DiscordError> for NotGiven {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

/// Gives the role, for `hours` when they are said. `false` when there was
/// nothing to give: who left, a role that is gone, that makes an administrator
/// or that the bot can't give, or one the member already has.
pub async fn give(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    hours: Option<i32>,
    reason: &str,
) -> Result<bool, NotGiven> {
    let server = server::server(guild_id).await?;
    let is_given = server
        .as_ref()
        .as_ref()
        .is_some_and(|server| is_given_by_itself(server, role_id));
    if !is_given || !BotReach::on(guild_id).await?.may_give(role_id) {
        tracing::warn!(guild_id, role_id, "rôle non attribuable automatiquement");
        return Ok(false);
    }
    let member = server::member(guild_id, user_id).await?;
    let Some(member) = member.as_ref() else {
        return Ok(false);
    };
    let has_role = member.has_role(role_id);

    let Some(hours) = hours.filter(|hours| *hours > 0) else {
        if !has_role {
            roles::give(guild_id, user_id, role_id, reason).await?;
        }
        return Ok(!has_role);
    };
    let gift = Gift {
        guild_id,
        user_id,
        role_id,
    };
    let known = known_end(db, gift).await?;
    let lasts = TimeDelta::hours(i64::from(hours));
    let given = give_until(db, gift, (known, has_role), lasts, reason).await?;
    Ok(given != Given::BySomeoneElse)
}

/// Gives the role for as long as `lasts`, and says what became of it. A role that has to be
/// taken back is written under the server it is on, whatever its network.
// Bot: effects.ts, `AddTemporaryRole`, which wrote it under the main server of the network:
// it was never taken back from a member of another one.
pub async fn give_for(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    lasts: TimeDelta,
    reason: &str,
) -> Result<Given, NotGiven> {
    let gift = Gift {
        guild_id,
        user_id,
        role_id,
    };
    let member = server::ask_member(guild_id, user_id).await?;
    let has_role = member.ok_or(NotGiven::Gone)?.has_role(role_id);
    let known = known_end(db, gift).await?;
    let is_someone_elses = known.is_none() && has_role;
    if !is_someone_elses && !may_be_given(guild_id, role_id).await? {
        return Err(NotGiven::Administrator);
    }
    give_until(db, gift, (known, has_role), lasts, reason).await
}

async fn may_be_given(guild_id: &str, role_id: &str) -> Result<bool, DiscordError> {
    let known = server::server(guild_id).await?;
    if let Some(server) = known.as_ref()
        && server.roles.iter().any(|role| role.id == role_id)
    {
        return Ok(is_given_by_itself(server, role_id));
    }
    // Made since the server was last asked for.
    let server = server::ask_server(guild_id).await?;
    Ok(server.is_some_and(|server| is_given_by_itself(&server, role_id)))
}

/// When the role, given for a time already, is taken back.
async fn known_end(db: &ADb, gift: Gift<'_>) -> Result<Option<NaiveDateTime>, DbErr> {
    search!(Entity =>
        GuildId eq gift.guild_id, UserId eq gift.user_id, RoleId eq gift.role_id)
    .into_select()
    .select_only()
    .column(Column::ExpiresAt)
    .into_tuple()
    .one(db)
    .await
}

async fn give_until(
    db: &ADb,
    gift: Gift<'_>,
    (known, has_role): (Option<NaiveDateTime>, bool),
    lasts: TimeDelta,
    reason: &str,
) -> Result<Given, NotGiven> {
    let Gift {
        guild_id,
        user_id,
        role_id,
    } = gift;
    // Someone else gave it: taking it back at the end would be wrong.
    if known.is_none() && has_role {
        return Ok(Given::BySomeoneElse);
    }

    let asked = now() + lasts;
    let ends_at = known.map_or(asked, |known| Ord::max(known, asked));
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        role_id: Set(role_id.to_string()),
        expires_at: Set(ends_at),
        attempts: Set(0),
        updated_at: Set(now()),
        ..Default::default()
    };
    // Before the role: the other way, a failure in between would leave it for
    // good.
    Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId, Column::RoleId])
                .update_columns([Column::ExpiresAt, Column::Attempts, Column::UpdatedAt])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    if has_role {
        return Ok(Given::Kept);
    }
    if let Err(error) = roles::give(guild_id, user_id, role_id, reason).await {
        if known.is_none() {
            Entity::delete_many()
                .filter(Column::GuildId.eq(guild_id))
                .filter(Column::UserId.eq(user_id))
                .filter(Column::RoleId.eq(role_id))
                .exec(db)
                .await?;
        }
        return Err(error.into());
    }
    Ok(Given::Added)
}
