//! The members of the staff who come back: who may have their roles again, and their line in
//! the staff.
use runique::{prelude::*, sea_orm::ExprTrait};

use crate::failed;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use discord_shared::failures::Failed;
use entities_team::{staff_blacklist as blacklist, staff_member, staff_role as grade};
use guild_staff_file::{Known, NewMember, Team, add};

/// Whether they are suspended, or kept out of the staff.
pub async fn is_barred(engine: &AEngine, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let team = Team::of(engine, guild_id).await;
    let Some(line) = line_of(&team, user_id).await? else {
        return Ok(false);
    };
    if line.suspended_at.is_some() {
        return Ok(true);
    }
    let end = blacklist::Column::EndDate;
    let still_runs = end.is_null().or(end.gt(now()));
    let kept_out = search!(blacklist::Entity =>
        StaffUserId eq line.id.as_str(), IsActive eq true)
    .filter(still_runs)
    .count(team.db())
    .await?;
    Ok(kept_out > 0)
}

async fn line_of(team: &Team, user_id: &str) -> Result<Option<staff_member::Model>, DbErr> {
    search!(staff_member::Entity => GuildId eq team.data_id.as_str(), UserId eq user_id)
        .first(team.db())
        .await
}

/// Puts in the staff again who was just given back the role of a grade, the highest of them.
/// A line still there stays as it is, with its grade and its dates.
pub async fn enter_again(engine: &AEngine, guild_id: &str, user_id: &str, given: &[&str]) {
    let team = Team::of(engine, guild_id).await;
    match enter(&team, user_id, given).await {
        Ok(true) => forget_server_at_once(engine, guild_id).await,
        Ok(false) => {}
        Err(failure) => {
            tracing::error!(%failure, guild_id, user_id, "membre revenu non remis au staff");
        }
    }
}

async fn enter(team: &Team, user_id: &str, given: &[&str]) -> Result<bool, Failed> {
    let highest = grade::Entity::find()
        .filter(grade::Column::GuildId.eq(team.data_id.as_str()))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::DiscordRoleId.is_in(given.iter().copied()))
        .order_by_desc(grade::Column::Level)
        .one(team.db())
        .await?;
    let Some(grade) = highest else {
        return Ok(false);
    };
    if line_of(team, user_id).await?.is_some() {
        return Ok(false);
    }
    let new = NewMember {
        user_id,
        grade: &grade.name,
        // Asked of Discord.
        known: Known::default(),
        place: None,
    };
    add(team, new).await.map_err(failed)?;
    Ok(true)
}
