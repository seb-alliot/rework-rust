//! The switches of an emergency: the raid mode, the locks on arrivals and on private
//! messages, and the invitations suspended.
// Bot: raidProtectionService.ts, inviteGuardService.ts.
mod raid_alert;
pub(crate) mod raid_log;

use runique::chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{current_lang, t, with_lang},
    utils::aliases::ADb,
};

use crate::{
    Doing, answer_of, enter,
    settings::{of_server, shown_settings, tell_changed},
};
use base_bot::told::after_write::{RAID_MODE, tell_bot};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::{
    requests::a_few_at_once,
    server_content::{invitations, server, server_settings::close_for_incident},
};
use base_web::{request::JsonBody, response::Failure};
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_core::{
    access::{InGuild, Own},
    language,
};
use guild_moderation::bot_texts::said;

/// Discord closes a server for a day at the most: the bot asks again while it lasts.
const LONGEST_CLOSED: TimeDelta = TimeDelta::hours(24);
/// The action of the raid mode that closes the server to newcomers.
const LOCK: &str = "LOCK";

/// What is closed until somebody opens it again, or until a date.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    Arrivals,
    PrivateMessages,
}

pub async fn send_raid_mode(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let saved = switch_raid_mode(&engine, &member, is_on(&sent)).await?;
    Ok(answer_of("config", shown_settings(&saved)))
}

pub async fn send_arrivals_lock(
    engine: Extension<AEngine>,
    member: Own,
    sent: JsonBody,
) -> Result<Response, Failure> {
    send_lock(engine, member, sent, Lock::Arrivals).await
}

pub async fn send_messages_lock(
    engine: Extension<AEngine>,
    member: Own,
    sent: JsonBody,
) -> Result<Response, Failure> {
    send_lock(engine, member, sent, Lock::PrivateMessages).await
}

/// `{ active, hours? }`
async fn send_lock(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
    lock: Lock,
) -> Result<Response, Failure> {
    let hours = sent["hours"].as_f64().filter(|hours| *hours > 0.0);
    let until = hours
        .and_then(|hours| TimeDelta::try_milliseconds((hours * 3_600_000.0) as i64))
        .and_then(|lasts| now().checked_add_signed(lasts));
    let saved = switch_lock(&engine, &member, lock, is_on(&sent), until).await?;
    Ok(answer_of("config", shown_settings(&saved)))
}

pub async fn send_invite_emergency(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (saved, removed) = switch_invite_emergency(&engine, &member, is_on(&sent)).await?;
    let answer = json!({ "config": shown_settings(&saved), "deleted": removed });
    Ok(Json(answer).into_response())
}

fn is_on(sent: &Value) -> bool {
    sent["active"].as_bool().unwrap_or(false)
}

/// Refuses who may not change the protection, and a server the bot left.
async fn check(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await?;
    if server::server(&member.guild_id).await?.is_some() {
        return Ok(());
    }
    let why = t("api.audit_server_not_found");
    Err(Failure::refused(StatusCode::NOT_FOUND, &why))
}

/// Turned on by hand, the raid mode lasts until it is turned off by hand.
pub async fn switch_raid_mode(
    engine: &AEngine,
    member: &InGuild,
    is_on: bool,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    check(db, member).await?;
    let before = of_server(db, guild_id).await?;
    let mut changes: ActiveModel = before.into();
    set_raid_mode(&mut changes, is_on);
    let saved = changes.update(db).await?;
    raid_log::follow(db, &saved).await;
    forget_server_at_once(engine, guild_id).await;

    // Discord is asked last: the bot asks again within the hour what it refuses now.
    if saved.anti_raid_action == LOCK
        && let Err(error) = close_as_set(&saved).await
    {
        tracing::error!(%error, guild_id, "arrivées non fermées ou non rouvertes");
    }
    tell_raid_mode(db, &saved, &member.session.user_id).await;
    let action = if is_on {
        "Mode raid activé manuellement"
    } else {
        "Mode raid désactivé"
    };
    tell_changed(engine, member, action).await;
    Ok(saved)
}

/// Writes the raid mode in `row`, as turned on or off by hand.
pub(crate) fn set_raid_mode(row: &mut ActiveModel, is_on: bool) {
    row.raid_mode_active = Set(is_on);
    row.raid_mode_activated_at = Set(is_on.then(now));
    row.raid_mode_manual = Set(is_on);
}

/// Tells the staff that `user_id` turned the raid mode on, or the bot that it is over: it
/// counts the arrivals, and those of the raid must not start it again.
pub(crate) async fn tell_raid_mode(db: &ADb, saved: &Model, user_id: &str) {
    if saved.raid_mode_active {
        raid_alert::post_alert(db, saved, user_id).await;
    } else {
        tell_bot(&saved.guild_id, RAID_MODE);
    }
}

/// Closes or opens the server, `until` a date when there is one.
pub async fn switch_lock(
    engine: &AEngine,
    member: &InGuild,
    lock: Lock,
    is_on: bool,
    until: Option<NaiveDateTime>,
) -> Result<Model, Failure> {
    let db = &engine.db;
    check(db, member).await?;
    let before = of_server(db, &member.guild_id).await?;
    let until = until.filter(|_| is_on);
    let mut changes: ActiveModel = before.into();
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
    forget_server_at_once(engine, &member.guild_id).await;
    close_as_set(&saved).await?;

    let name = match lock {
        Lock::Arrivals => "Join lock",
        Lock::PrivateMessages => "DM lock",
    };
    let action = format!("{name} {}", if is_on { "activé" } else { "désactivé" });
    tell_changed(engine, member, &action).await;
    Ok(saved)
}

/// Has Discord close what the settings close, and open the rest.
pub(crate) async fn close_as_set(saved: &Model) -> Result<(), base_discord::DiscordError> {
    let in_raid = saved.raid_mode_active && saved.anti_raid_action == LOCK;
    let end = now() + LONGEST_CLOSED;
    close_for_incident(
        &saved.guild_id,
        (saved.join_lock_enabled || in_raid).then_some(end),
        saved.dm_lock_enabled.then_some(end),
    )
    .await
}

/// Suspends the invitations: those of the server are removed, but the bot's own, and the
/// bot removes each new one. Returns how many went.
pub async fn switch_invite_emergency(
    engine: &AEngine,
    member: &InGuild,
    is_on: bool,
) -> Result<(Model, usize), Failure> {
    let db = &engine.db;
    check(db, member).await?;
    let before = of_server(db, &member.guild_id).await?;
    let mut changes: ActiveModel = before.into();
    changes.invite_emergency_enabled = Set(is_on);
    if is_on {
        changes.invite_guard_enabled = Set(true);
    }
    let saved = changes.update(db).await?;
    forget_server_at_once(engine, &member.guild_id).await;

    let removed = if is_on {
        // To the end, even when the page is closed meanwhile.
        let work = remove_invitations(db.clone(), member.guild_id.clone());
        let work = tokio::spawn(with_lang(current_lang(), work)).await;
        work.unwrap_or_else(|error| {
            tracing::error!(%error, "suppression des invitations interrompue");
            0
        })
    } else {
        0
    };
    let action = if is_on {
        format!("Mode urgence invitations activé ({removed} supprimées)")
    } else {
        "Mode urgence invitations désactivé".to_string()
    };
    tell_changed(engine, member, &action).await;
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
