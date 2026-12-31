//! The challenges nobody answered in time, looked at every minute.
// Bot: captchaService.ts, `expireOverdueCaptchaSessions` and `recoverStrandedVoiceSessions`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use super::{Captcha, challenge, decision::is_in_force, journal, outcome, sessions};
use crate::{refused, settings};
use base_database::db::now;
use base_discord::server_content::server;
use discord_shared::{failures::Failed, servers::is_still_served};
use entities_protection::captcha_session::{ActiveModel, Column, Entity, Model as Session};

/// Who is sent back to the captcha is never kicked for being late: they have a day more.
const MORE_TIME: TimeDelta = TimeDelta::days(1);
/// By server and by passage: the others wait for the next minute.
const MOST_AT_ONCE: u64 = 100;

pub async fn end_overdue(engine: &AEngine) -> Result<(), Failed> {
    for guild_id in servers_with(&engine.db, overdue()).await? {
        if let Err(failure) = end_those_of(engine, &guild_id).await {
            tracing::error!(%failure, guild_id, "captchas échus non terminés");
        }
    }
    Ok(())
}

/// The voice said its codes one member at a time, in a line the bot forgets when it stops:
/// who was in it has the picture, rather than being punished for it.
pub async fn free_stranded(engine: &AEngine) -> Result<(), Failed> {
    for guild_id in servers_with(&engine.db, stranded()).await? {
        if let Err(failure) = free_those_of(engine, &guild_id).await {
            tracing::error!(%failure, guild_id, "captchas vocaux bloqués non repris");
        }
    }
    Ok(())
}

fn overdue() -> Condition {
    Condition::all()
        .add(Column::Status.eq(sessions::PENDING))
        .add(Column::ExpiresAt.lte(now()))
}

fn stranded() -> Condition {
    Condition::all()
        .add(Column::Status.eq(sessions::PENDING))
        .add(Column::AwaitingTurn.eq(true))
}

/// The servers of this bot that have such sessions: those of another one don't take the
/// place of its own.
async fn servers_with(db: &ADb, wanted: Condition) -> Result<Vec<String>, DbErr> {
    let guild_ids = Entity::find()
        .select_only()
        .column(Column::GuildId)
        .distinct()
        .filter(wanted)
        .into_tuple::<String>()
        .all(db)
        .await?;
    let mut served = Vec::new();
    for guild_id in guild_ids {
        if is_still_served(&guild_id).await {
            served.push(guild_id);
        }
    }
    Ok(served)
}

async fn end_those_of(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let db = &engine.db;
    let put_off = ActiveModel {
        expires_at: Set(now() + MORE_TIME),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(put_off)
        .filter(overdue())
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Reverify.eq(true))
        .exec(db)
        .await?;

    // Who waits for their turn in the voice hasn't heard their code yet.
    let late = search!(Entity => GuildId eq guild_id, Reverify eq false, AwaitingTurn eq false)
        .filter(overdue())
        .limit(MOST_AT_ONCE)
        .all(db)
        .await?;
    if late.is_empty() {
        return Ok(());
    }
    let settings = settings::read(db, guild_id).await?;
    let Some(settings) = settings.filter(is_in_force) else {
        for session in late {
            sessions::close(db, &session, sessions::EXPIRED).await?;
        }
        return Ok(());
    };
    let captcha = Captcha::of(engine, &settings).await;
    for session in late {
        if let Err(failure) = end(&captcha, &session).await {
            let user_id = session.user_id.as_str();
            tracing::error!(%failure, guild_id, user_id, "captcha échu non terminé");
        }
    }
    Ok(())
}

async fn end(captcha: &Captcha<'_>, session: &Session) -> Result<(), Failed> {
    let user_id = session.user_id.as_str();
    // Discord out of reach, the session waits: ended now, it would leave them behind the role.
    let member = server::ask_member(captcha.guild_id(), user_id).await;
    let member = member.map_err(refused)?;
    if !sessions::close(captcha.db(), session, sessions::EXPIRED).await? {
        return Ok(());
    }
    outcome::remove_challenge(captcha, session).await;
    let is_kept_out = member
        .zip(captcha.unverified_role_id())
        .is_some_and(|(member, role_id)| member.has_role(role_id));
    if is_kept_out {
        let action = outcome::turn_away(captcha, user_id, "x7_captcha_fail_reason_expired").await;
        let values = [("user", user_id), ("action", action.as_str())];
        journal::log(captcha, "x7_captcha_log_expired", &values).await;
    }
    Ok(())
}

async fn free_those_of(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let db = &engine.db;
    let settings = settings::read(db, guild_id).await?;
    let Some(settings) = settings.filter(is_in_force) else {
        return Ok(());
    };
    let captcha = Captcha::of(engine, &settings).await;
    // Who is still in the line of the voice would be left out here.
    let too_long_ago = now() - captcha.time_given();
    let waiting = search!(Entity => GuildId eq guild_id, CreatedAt lte too_long_ago)
        .filter(stranded())
        .limit(MOST_AT_ONCE)
        .all(db)
        .await?;
    for session in waiting {
        if let Err(failure) = free(&captcha, &session).await {
            let user_id = session.user_id.as_str();
            tracing::error!(%failure, guild_id, user_id, "captcha vocal bloqué non repris");
        }
    }
    Ok(())
}

async fn free(captcha: &Captcha<'_>, session: &Session) -> Result<(), Failed> {
    let (db, user_id) = (captcha.db(), session.user_id.as_str());
    let member = server::ask_member(captcha.guild_id(), user_id).await;
    if member.map_err(refused)?.is_none() {
        sessions::close(db, session, sessions::EXPIRED).await?;
        return Ok(());
    }
    // The message is forgotten before it is removed: it would be posted again.
    let changes = ActiveModel {
        mode: Set(sessions::IMAGE.to_string()),
        awaiting_turn: Set(false),
        message_id: Set(None),
        expires_at: Set(captcha.ends_at()),
        ..<ActiveModel as Default>::default()
    };
    if !sessions::change(db, session, changes).await? {
        return Ok(());
    }
    outcome::remove_challenge(captcha, session).await;
    let shown = Session {
        mode: sessions::IMAGE.to_string(),
        ..session.clone()
    };
    challenge::send(captcha, &shown).await?;
    journal::log(captcha, "x7_captcha_log_stranded", &[("user", user_id)]).await;
    Ok(())
}
