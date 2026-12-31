//! What the switches of an emergency do to a server, whoever asks for it: the dashboard, a
//! command or a button of the bot, or time that ran out.
use runique::chrono::TimeDelta;
use runique::{
    aliases::ADb,
    prelude::*,
    translation::{current_lang, with_lang},
};

use super::{LOCK, Lock, close_as_set, raid_log, set_raid_mode, tell_raid_mode};
use crate::settings::of_server;
use base_database::db::now;
use base_discord::{
    requests::a_few_at_once,
    server_content::{invitations, server},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_protection::raid_protection_config::{ActiveModel, Column, Entity, Model};
use guild_core::language;
use guild_moderation::bot_texts::said;

/// Turns the raid mode on or off by hand, for `user_id`.
pub async fn turn_raid_mode(
    engine: &AEngine,
    guild_id: &str,
    is_on: bool,
    user_id: &str,
) -> Result<Model, DbErr> {
    let db = &engine.db;
    let mut changes: ActiveModel = of_server(db, guild_id).await?.into();
    set_raid_mode(&mut changes, is_on);
    let saved = changes.update(db).await?;
    follow_raid_mode(engine, &saved).await;
    tell_raid_mode(db, &saved, user_id).await;
    Ok(saved)
}

/// Turns the raid mode on by itself, too many having joined at once. Of those who come
/// together, only the first turns it on: the staff is told once.
pub(crate) async fn begin_raid_mode(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let mut begun = ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    set_raid_mode(&mut begun, true);
    begun.raid_mode_manual = Set(false);
    let begun = Entity::update_many()
        .set(begun)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::RaidModeActive.eq(false))
        .exec_with_returning(&engine.db)
        .await?;
    let Some(saved) = begun.first() else {
        return Ok(());
    };
    tracing::warn!(guild_id, "vague d'arrivées, mode raid activé");
    follow_raid_mode(engine, saved).await;
    // Nobody is named for a raid mode that begins by itself.
    tell_raid_mode(&engine.db, saved, "").await;
    Ok(())
}

/// Ends the raid mode that began by itself, as `started` says it, once the server had it
/// for as long as it wants. Nothing happens when somebody changed it meanwhile.
pub async fn end_overdue_raid_mode(engine: &AEngine, started: &Model) -> Result<bool, DbErr> {
    let lasts = i64::from(started.anti_raid_auto_disable_minutes);
    let Some(began_at) = started.raid_mode_activated_at else {
        return Ok(false);
    };
    if now() < began_at + TimeDelta::minutes(lasts) {
        return Ok(false);
    }
    let mut over = ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    set_raid_mode(&mut over, false);
    let ended = Entity::update_many()
        .set(over)
        .filter(Column::GuildId.eq(started.guild_id.as_str()))
        .filter(Column::RaidModeActive.eq(true))
        .filter(Column::RaidModeManual.eq(false))
        .filter(Column::RaidModeActivatedAt.eq(began_at))
        .exec_with_returning(&engine.db)
        .await?;
    let Some(saved) = ended.first() else {
        return Ok(false);
    };
    follow_raid_mode(engine, saved).await;
    // Nobody is named for a raid mode that ends.
    tell_raid_mode(&engine.db, saved, "").await;
    Ok(true)
}

/// What a raid mode just turned on or off changes elsewhere.
async fn follow_raid_mode(engine: &AEngine, saved: &Model) {
    let guild_id = saved.guild_id.as_str();
    raid_log::follow(&engine.db, saved).await;
    forget_server_at_once(engine, guild_id).await;

    // Discord is asked last: the bot asks again within the hour what it refuses now.
    if saved.anti_raid_action == LOCK
        && let Err(error) = close_as_set(saved).await
    {
        tracing::error!(%error, guild_id, "arrivées non fermées ou non rouvertes");
    }
}

/// Closes or opens the server, `until` a date when there is one.
pub async fn turn_lock(
    engine: &AEngine,
    guild_id: &str,
    lock: Lock,
    is_on: bool,
    until: Option<NaiveDateTime>,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let until = until.filter(|_| is_on);
    let mut changes: ActiveModel = of_server(db, guild_id).await?.into();
    match lock {
        Lock::Arrivals => {
            changes.join_lock_enabled = Set(is_on);
            changes.join_lock_until = Set(until);
        }
        Lock::PrivateMessages => {
            changes.dm_lock_enabled = Set(is_on);
            changes.dm_lock_until = Set(until);
        }
    }
    let saved = changes.update(db).await?;
    forget_server_at_once(engine, guild_id).await;
    close_as_set(&saved).await?;
    Ok(saved)
}

/// Suspends the invitations: those of the server are removed, but the bot's own, and the
/// bot removes each new one. Returns how many went.
pub async fn turn_invite_emergency(
    engine: &AEngine,
    guild_id: &str,
    is_on: bool,
) -> Result<(Model, usize), DbErr> {
    let db = &engine.db;
    let mut changes: ActiveModel = of_server(db, guild_id).await?.into();
    changes.invite_emergency_enabled = Set(is_on);
    if is_on {
        changes.invite_guard_enabled = Set(true);
    }
    let saved = changes.update(db).await?;
    forget_server_at_once(engine, guild_id).await;
    if !is_on {
        return Ok((saved, 0));
    }

    // To the end, even when the page is closed meanwhile.
    let work = remove_invitations(db.clone(), guild_id.to_string());
    let work = tokio::spawn(with_lang(current_lang(), work)).await;
    let removed = work.unwrap_or_else(|error| {
        tracing::error!(%error, "suppression des invitations interrompue");
        0
    });
    Ok((saved, removed))
}

async fn remove_invitations(db: ADb, guild_id: String) -> usize {
    const AT_ONCE: usize = 4;

    let (all, bot_id) = match tokio::try_join!(invitations::of_server(&guild_id), server::bot_id())
    {
        Ok(read) => read,
        Err(error) => {
            tracing::warn!(%error, guild_id, "invitations non lues, aucune supprimée");
            return 0;
        }
    };
    let lang = language::spoken_on(&db, &guild_id).await;
    let reason = said(lang, "x7_inviteguard_emergency_enabled_reason", &[]);
    let work = all.into_iter().filter(|invitation| {
        let inviter = invitation.inviter.as_ref();
        inviter.is_none_or(|inviter| inviter.id != bot_id)
    });
    let work = work.map(|invitation| {
        let reason = reason.clone();
        async move {
            let code = invitation.code;
            let removed = invitations::remove(&code, &reason).await;
            removed
                .inspect_err(|error| tracing::warn!(%error, code, "invitation non supprimée"))
                .is_ok()
        }
    });
    let done = a_few_at_once(AT_ONCE, work.collect()).await;
    done.into_iter().filter(|is_gone| *is_gone).count()
}
