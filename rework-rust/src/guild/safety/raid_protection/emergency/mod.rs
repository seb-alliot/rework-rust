//! The switches of an emergency: the raid mode, the locks on arrivals and on private
//! messages, and the invitations suspended.
// Bot: raidProtectionService.ts, inviteGuardService.ts.
pub mod on_server;
pub(crate) mod raid_alert;
pub(crate) mod raid_log;

use runique::{
    aliases::ADb,
    chrono::TimeDelta,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{
    Doing, arrivals, enter,
    settings::{shown_settings, tell_changed},
};
use base_bot::told::after_write::{RAID_MODE, tell_bot};
use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::{server, server_settings::close_for_incident},
};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_core::access::{InGuild, Own};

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
    check(&engine.db, member).await?;
    let user_id = &member.session.user_id;
    let saved = on_server::turn_raid_mode(engine, &member.guild_id, is_on, user_id).await?;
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

/// Tells the staff that `user_id` turned the raid mode on, or the bots that it is over: they
/// count the arrivals, and those of the raid must not start it again. The TypeScript bot
/// passes it on to the Rust one, a process of its own when the dashboard ends the raid mode.
pub(crate) async fn tell_raid_mode(db: &ADb, saved: &Model, user_id: &str) {
    if saved.raid_mode_active {
        raid_alert::post_alert(db, saved, user_id).await;
    } else {
        arrivals::forget_recent(&saved.guild_id);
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
    check(&engine.db, member).await?;
    let saved = on_server::turn_lock(engine, &member.guild_id, lock, is_on, until).await?;

    let name = match lock {
        Lock::Arrivals => "Join lock",
        Lock::PrivateMessages => "DM lock",
    };
    let action = format!("{name} {}", if is_on { "activé" } else { "désactivé" });
    tell_changed(engine, member, &action).await;
    Ok(saved)
}

/// Whether nobody may join: the lock is on, or a raid mode that locks.
pub fn are_arrivals_closed(settings: &Model) -> bool {
    settings.join_lock_enabled || (settings.raid_mode_active && settings.anti_raid_action == LOCK)
}

/// Has Discord close what the settings close, and open the rest.
pub async fn close_as_set(saved: &Model) -> Result<(), DiscordError> {
    let end = now() + LONGEST_CLOSED;
    close_for_incident(
        &saved.guild_id,
        are_arrivals_closed(saved).then_some(end),
        saved.dm_lock_enabled.then_some(end),
    )
    .await
}

/// Suspends the invitations, or lets them be made again. Returns how many went.
pub async fn switch_invite_emergency(
    engine: &AEngine,
    member: &InGuild,
    is_on: bool,
) -> Result<(Model, usize), Failure> {
    check(&engine.db, member).await?;
    let (saved, removed) =
        on_server::turn_invite_emergency(engine, &member.guild_id, is_on).await?;
    let action = if is_on {
        format!("Mode urgence invitations activé ({removed} supprimées)")
    } else {
        "Mode urgence invitations désactivé".to_string()
    };
    tell_changed(engine, member, &action).await;
    Ok((saved, removed))
}
