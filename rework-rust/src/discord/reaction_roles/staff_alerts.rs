//! What the owner of the server is told when a menu stops working: at most once an hour
//! for the same trouble, and not at each click.
use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::{prelude::*, translation::Lang};

use super::bot_access::Blocker;
use base_database::db::now;
use base_redis::{connection::shared_redis, shared_with_bot::forget_key};
use base_settings::SETTINGS;
use discord_shared::language::{said, said_with};
use entities_settings::notification;
use guild_core::language;
use member_notifications::{
    kinds::{Kind, REACTION_ROLE_BLOCKED, REACTION_ROLE_MESSAGE_DELETED, Severity},
    sending::{Notice, Ways, send_by},
};

const SECONDS_BETWEEN: u32 = 3600;

/// A role the bot can't give, or that was deleted.
pub struct BlockedRole<'a> {
    pub id: &'a str,
    /// Its identifier when nobody knows its name any more.
    pub name: &'a str,
    pub blocker: Blocker,
}

struct Alert<'a> {
    guild_id: &'a str,
    owner_id: &'a str,
    kind: &'static Kind,
    /// The same trouble has the same.
    group_key: String,
    title: String,
    message: String,
}

pub async fn tell_role_blocked(
    engine: &AEngine,
    guild_id: &str,
    owner_id: &str,
    menu_titles: &str,
    role: &BlockedRole<'_>,
) {
    let lang = spoken(engine, guild_id).await;
    let why = match role.blocker {
        Blocker::Missing => "ntf_reaction_role_missing",
        Blocker::Managed => "ntf_reaction_role_managed",
        Blocker::NoPermission => "ntf_reaction_role_no_permission",
        Blocker::TooHigh => "ntf_reaction_role_too_high",
    };
    let alert = Alert {
        guild_id,
        owner_id,
        kind: &REACTION_ROLE_BLOCKED,
        group_key: format!("reaction-role-blocked:{}", role.id),
        title: said_with(
            lang,
            "ntf_reaction_role_blocked_title",
            &[("menu", menu_titles)],
        ),
        message: said_with(lang, why, &[("role", role.name)]),
    };
    send_or_log(engine, &alert).await;
}

pub async fn tell_message_deleted(
    engine: &AEngine,
    guild_id: &str,
    owner_id: &str,
    menu_id: &str,
    menu_title: &str,
) {
    let lang = spoken(engine, guild_id).await;
    let alert = Alert {
        guild_id,
        owner_id,
        kind: &REACTION_ROLE_MESSAGE_DELETED,
        group_key: format!("reaction-role-message-deleted:{menu_id}"),
        title: said_with(
            lang,
            "ntf_reaction_role_message_deleted_title",
            &[("menu", menu_title)],
        ),
        message: said(lang, "ntf_reaction_role_message_deleted"),
    };
    send_or_log(engine, &alert).await;
}

async fn spoken(engine: &AEngine, guild_id: &str) -> Lang {
    language::chosen(&engine.db, guild_id).await
}

async fn send_or_log(engine: &AEngine, alert: &Alert<'_>) {
    if let Err(error) = send(engine, alert).await {
        let (guild_id, group_key) = (alert.guild_id, alert.group_key.as_str());
        tracing::warn!(%error, guild_id, group_key, "alerte de menu de rôles non envoyée");
    }
}

async fn send(engine: &AEngine, alert: &Alert<'_>) -> Result<(), DbErr> {
    let hour = format!("reaction-role-alert:{}:{}", alert.guild_id, alert.group_key);
    if was_just_told(&engine.db, alert).await? || !open_hour(engine, &hour).await {
        return Ok(());
    }
    // A whole address: an owner who isn't in the staff is given no other.
    let link = format!(
        "{}/reaction-roles?guild={}",
        SETTINGS.dashboard_url, alert.guild_id
    );
    let notice = Notice {
        guild_id: alert.guild_id,
        user_id: alert.owner_id,
        kind: alert.kind,
        title: &alert.title,
        message: &alert.message,
        severity: Severity::Warning,
        link: Some(&link),
        actor_id: None,
        data: None,
    };
    let ways = Ways {
        group_key: Some(&alert.group_key),
        ..Ways::default()
    };
    let sent = send_by(&engine.db, notice, ways).await;
    if sent.is_err() {
        forget_key(engine, &hour).await;
    }
    sent
}

/// Whether the inbox has the alert since less than an hour, whichever bot wrote it.
async fn was_just_told(db: &ADb, alert: &Alert<'_>) -> Result<bool, DbErr> {
    let group_key = alert.group_key.as_str();
    let last = search!(
        notification::Entity =>
        GuildId eq alert.guild_id, UserId eq alert.owner_id, GroupKey eq group_key,
        desc UpdatedAt
    )
    .first(db)
    .await?;
    Ok(last.is_some_and(|last| {
        let elapsed = now() - last.updated_at;
        elapsed.num_seconds() < i64::from(SECONDS_BETWEEN)
    }))
}

/// Opens the hour of an alert; `false` when it is open already. The inbox isn't enough:
/// an owner who isn't in the staff has none, and two clicks at once would both find it
/// empty. Without Redis, the inbox alone decides.
async fn open_hour(engine: &AEngine, key: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(SECONDS_BETWEEN.into()));
    let set: RedisResult<Option<String>> = redis.set_options(key, "rust", only_first).await;
    match set {
        Ok(set) => set.is_some(),
        Err(error) => {
            tracing::warn!(%error, key, "délai entre deux alertes illisible");
            true
        }
    }
}
