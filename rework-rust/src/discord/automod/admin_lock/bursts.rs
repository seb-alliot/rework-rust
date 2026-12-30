//! Many destructive actions at once: a stolen account, for sure. Who does them loses the
//! roles that make them administrator, and nothing else.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::{
    aliases::ADb,
    prelude::{Duration, HashMap, LazyLock, tracing},
    translation::Lang,
};
use twilight_model::guild::audit_log::AuditLogEventType;

use super::{
    insisting::insisting,
    notices::{field, red, tell_staff, write_to_owner},
    settings::Settings,
    trust::{Trust, trust_in},
    windows::{Window, is_too_much},
};
use crate::refused;
use base_discord::{
    members::roles,
    requests::messages::Embed,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Role},
};
use discord_shared::failures::Failed;
use guild_core::language;
use guild_moderation::bot_texts::said;

/// After a suspension, the time the same member isn't looked at again.
const PAUSE: Duration = Duration::from_secs(5 * 60);
/// The same for who the server trusts: Discord isn't asked again at each of their actions.
const TRUSTED_FOR: Duration = Duration::from_secs(60);

/// Until when each member is left alone, by server and member.
static LEFT_ALONE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

pub fn is_destructive(action: AuditLogEventType) -> bool {
    matches!(
        action,
        AuditLogEventType::ChannelDelete
            | AuditLogEventType::MemberBanAdd
            | AuditLogEventType::MemberKick
            | AuditLogEventType::RoleUpdate
            | AuditLogEventType::WebhookCreate
            | AuditLogEventType::InviteCreate
    )
}

/// Notes one more action of the member, and tells whether it is one too many.
pub fn is_one(guild_id: &str, user_id: &str, settings: &Settings) -> bool {
    let window = |most: i32, seconds: i32| Window {
        most,
        lasts: Duration::from_secs(u64::try_from(seconds).unwrap_or_default()),
    };
    let windows = [
        window(
            settings.burst_suspend_fast_limit,
            settings.burst_suspend_fast_window_sec,
        ),
        window(
            settings.burst_suspend_slow_limit,
            settings.burst_suspend_slow_window_sec,
        ),
    ];
    is_too_much(&format!("{guild_id}:{user_id}:burst"), &windows)
}

/// `false` when the member is left alone for now.
fn start_pause(key: &str) -> bool {
    let now = Instant::now();
    let mut left_alone = LEFT_ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    left_alone.retain(|_, until| *until > now);
    if left_alone.contains_key(key) {
        return false;
    }
    left_alone.insert(key.to_string(), now + PAUSE);
    true
}

fn end_pause(key: &str) {
    let mut left_alone = LEFT_ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    left_alone.remove(key);
}

fn shorten_pause(key: &str) {
    let mut left_alone = LEFT_ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    left_alone.insert(key.to_string(), Instant::now() + TRUSTED_FOR);
}

/// What came of a burst.
enum Outcome {
    Suspended,
    Trusted,
    /// They aren't an administrator, or aren't there any more.
    NothingToTake,
}

/// Takes the administrator roles of the member, unless the server trusts them.
pub async fn suspend(
    db: &ADb,
    guild_id: &str,
    settings: &Settings,
    user_id: &str,
) -> Result<(), Failed> {
    let key = format!("{guild_id}:{user_id}");
    if !start_pause(&key) {
        return Ok(());
    }
    let suspended = take_roles(db, guild_id, settings, user_id).await;
    match suspended {
        Ok(Outcome::Suspended) => {}
        Ok(Outcome::Trusted) => shorten_pause(&key),
        // Nothing was done: their next action is looked at.
        Ok(Outcome::NothingToTake) | Err(_) => end_pause(&key),
    }
    suspended.map(|_| ())
}

async fn take_roles(
    db: &ADb,
    guild_id: &str,
    settings: &Settings,
    user_id: &str,
) -> Result<Outcome, Failed> {
    let server = insisting(|| server::ask_server(guild_id)).await;
    let Some(server) = server.map_err(refused)? else {
        return Ok(Outcome::NothingToTake);
    };
    match trust_in(&server, settings, user_id).await {
        Trust::Given => return Ok(Outcome::Trusted),
        Trust::Denied => {}
        // Many actions may be a chore: nobody is suspended on a doubt.
        Trust::Unknown => return Err(Failed::Undelivered("auteur d'une rafale non identifié")),
    }
    let member = insisting(|| server::ask_member(guild_id, user_id)).await;
    let Some(member) = member.map_err(refused)? else {
        return Ok(Outcome::NothingToTake);
    };
    let held = server.roles_of(&member);
    let held: Vec<&Role> = held.filter(|role| role.grants(ADMINISTRATOR)).collect();
    if held.is_empty() {
        return Ok(Outcome::NothingToTake);
    }

    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "y1_adminlock_reason_burst", &[]);
    let mut is_failed = false;
    for role in &held {
        let taken = insisting(|| roles::take(guild_id, user_id, &role.id, &reason)).await;
        if let Err(error) = taken {
            tracing::warn!(%error, guild_id, user_id, role_id = role.id, "rôle non retiré");
            is_failed = true;
        }
    }
    let names: Vec<&str> = held.iter().map(|role| role.name.as_str()).collect();
    let names = names.join(", ");
    let embed = told(lang, user_id, &names, is_failed);
    tell_staff(db, guild_id, settings, embed.clone()).await;
    if !server.belongs_to(user_id) {
        write_to_owner(db, &server, &embed).await;
    }
    Ok(Outcome::Suspended)
}

fn told(lang: Lang, user_id: &str, names: &str, is_failed: bool) -> Embed {
    let text = |key: &str| said(lang, &format!("y1_adminlock_{key}"), &[]);
    let (title, description) = if is_failed {
        ("failed_title", "field_failed")
    } else {
        ("burst_title", "burst_desc")
    };
    let mut embed = red(text(title), Some(text(description)));
    embed.fields = vec![
        field(text("burst_field_member"), &format!("<@{user_id}>"), true),
        field(text("burst_field_roles"), names, true),
    ];
    embed
}
