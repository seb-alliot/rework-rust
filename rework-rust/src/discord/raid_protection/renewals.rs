//! Discord closes a server for a day at the most: what the staff closed for longer is
//! closed again before that, and opened when its time is over.
// Bot: raidProtectionService.ts, `renewActiveLocks`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use crate::refused;
use base_database::db::now;
use base_discord::server_content::server::{self, Server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_writing::sent_values::date_in;
use discord_shared::{failures::Failed, servers::is_still_served};
use entities_protection::raid_protection_config::{ActiveModel, Column, Entity, Model};
use guild_raid_protection::emergency::{are_arrivals_closed, close_as_set};

/// Longer than the hour between two passages: nothing opens in between.
const MARGIN: TimeDelta = TimeDelta::minutes(90);

/// Every hour.
pub async fn renew(engine: &AEngine) -> Result<(), Failed> {
    let closed = search!(Entity =>
        or(JoinLockEnabled eq true, DmLockEnabled eq true, RaidModeActive eq true))
    .all(&engine.db)
    .await?;
    for settings in closed {
        let guild_id = settings.guild_id.as_str();
        if !is_still_served(guild_id).await {
            continue;
        }
        if let Err(failure) = renew_one(engine, &settings).await {
            tracing::error!(%failure, guild_id, "fermetures du serveur non renouvelées");
        }
    }
    Ok(())
}

async fn renew_one(engine: &AEngine, settings: &Model) -> Result<(), Failed> {
    let guild_id = settings.guild_id.as_str();
    if let Some(saved) = open_overdue(&engine.db, settings).await? {
        forget_server_at_once(engine, guild_id).await;
        return close_as_set(&saved).await.map_err(refused);
    }
    let server = server::server(guild_id).await.map_err(refused)?;
    let is_due = (*server)
        .as_ref()
        .is_some_and(|server| ends_soon(server, settings));
    if is_due {
        close_as_set(settings).await.map_err(refused)?;
    }
    Ok(())
}

/// Turns off the locks whose date is over; `None` when none is, or when the staff changed
/// them meanwhile.
async fn open_overdue(db: &ADb, settings: &Model) -> Result<Option<Model>, DbErr> {
    let is_over = |until: Option<NaiveDateTime>| until.is_some_and(|until| until <= now());
    let mut opened = ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut unchanged = Condition::all();
    if settings.join_lock_enabled && is_over(settings.join_lock_until) {
        opened.join_lock_enabled = Set(false);
        opened.join_lock_until = Set(None);
        unchanged = unchanged.add(Column::JoinLockUntil.eq(settings.join_lock_until));
    }
    if settings.dm_lock_enabled && is_over(settings.dm_lock_until) {
        opened.dm_lock_enabled = Set(false);
        opened.dm_lock_until = Set(None);
        unchanged = unchanged.add(Column::DmLockUntil.eq(settings.dm_lock_until));
    }
    if unchanged.is_empty() {
        return Ok(None);
    }
    let saved = Entity::update_many()
        .set(opened)
        .filter(Column::GuildId.eq(settings.guild_id.as_str()))
        .filter(unchanged)
        .exec_with_returning(db)
        .await?;
    Ok(saved.into_iter().next())
}

/// Whether something that must stay closed is open, or will be before the next passage.
fn ends_soon(server: &Server, settings: &Model) -> bool {
    let limit = now() + MARGIN;
    let is_ending = |until: Option<&String>| {
        let until = until.and_then(|until| date_in(until));
        until.is_none_or(|until| until <= limit)
    };
    let closed = server.closed.as_ref();
    let arrivals = closed.and_then(|closed| closed.invites_disabled_until.as_ref());
    let messages = closed.and_then(|closed| closed.dms_disabled_until.as_ref());
    (are_arrivals_closed(settings) && is_ending(arrivals))
        || (settings.dm_lock_enabled && is_ending(messages))
}
