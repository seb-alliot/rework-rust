//! A role the bot gives by itself, without the staff: the reward of a quest, a
//! birthday. For a time, its end is written first and the bot takes the role
//! back once it is past.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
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
}

impl std::fmt::Display for NotGiven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => error.fmt(f),
            Self::Discord(error) => error.fmt(f),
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
    let known: Option<NaiveDateTime> =
        search!(Entity => GuildId eq guild_id, UserId eq user_id, RoleId eq role_id)
            .into_select()
            .select_only()
            .column(Column::ExpiresAt)
            .into_tuple()
            .one(db)
            .await?;
    // Someone else gave it: taking it back at the end would be wrong.
    if known.is_none() && has_role {
        return Ok(false);
    }

    let asked = now() + TimeDelta::hours(i64::from(hours));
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
        return Ok(true);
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
    Ok(true)
}
