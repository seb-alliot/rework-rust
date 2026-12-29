//! Putting a member in quarantine.
use runique::{
    prelude::*,
    translation::{Lang, t},
    utils::aliases::ADb,
};
use sea_query::OnConflict;

use super::{Settings, Source, nickname, of_member, settings_of, setup};
use base_database::db::now;
use base_discord::{
    members::{nickname_and_voice, roles},
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use entities_protection::member_jail::{ActiveModel, Column, Entity};

pub(crate) struct Entry<'a> {
    pub source: Source,
    pub reason: &'a str,
    /// Until somebody lifts it when `None`.
    pub release_at: Option<NaiveDateTime>,
    pub reason_on_discord: &'a str,
}

/// Gives the member the role of the quarantine in place of theirs. One already there
/// keeps the roles they had before.
pub(crate) async fn imprison(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    entry: Entry<'_>,
    lang: Lang,
) -> Result<(), Failure> {
    let refused = |key: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(key));
    let settings = settings_of(db, guild_id).await?;
    let Some(role_id) = settings.role_id.as_deref() else {
        return Err(refused("api.jail_not_set_up"));
    };
    let reach = BotReach::with_roles(guild_id, &[role_id]).await?;
    if !reach.knows(role_id) {
        return Err(refused("api.jail_not_set_up"));
    }
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        return Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.member_not_on_server"),
        ));
    };
    // Before anything: Discord would refuse in words nobody reads, or the member would
    // lose their roles without getting this one.
    if !reach.may_give(role_id) || !reach.has(MANAGE_ROLES) || !reach.is_over(&member) {
        return Err(refused("bot.b1_jail_role_unmanageable"));
    }
    let former = of_member(db, data_id, user_id).await?;
    setup::open_own_channel(guild_id, role_id, settings.channel_id.as_deref(), lang).await;

    let taken: Vec<String> = match &former {
        Some(former) => former.role_ids.clone().unwrap_or_default(),
        None if settings.strips_roles => member
            .role_ids()
            .filter(|id| *id != role_id && reach.may_give(id))
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    };
    // At once: apart, there would be a moment with both, or with none.
    let mut left: Vec<&str> = member
        .role_ids()
        .filter(|id| *id != role_id && !taken.iter().any(|taken| taken == id))
        .collect();
    left.push(role_id);
    let why = entry.reason_on_discord;
    roles::set_all(guild_id, user_id, &left, why).await?;

    // The role doesn't cut a voice call already going.
    if let Err(error) = nickname_and_voice::disconnect(guild_id, user_id, why).await {
        tracing::debug!(%error, guild_id, user_id, "membre en quarantaine non sorti du vocal");
    }
    let is_locked = former.as_ref().is_some_and(|former| former.nick_locked);
    let locked = if is_locked {
        None
    } else {
        lock_nickname(guild_id, &member, &settings, &reach, why).await
    };
    save(db, data_id, user_id, entry, taken, locked).await?;
    Ok(())
}

/// The name the member had, once the padlock is before it. Without the right to rename
/// them, the quarantine goes on without it.
async fn lock_nickname(
    guild_id: &str,
    member: &Member,
    settings: &Settings,
    reach: &BotReach,
    why: &str,
) -> Option<Option<String>> {
    let is_wanted = settings.locks_nickname && !nickname::is_locked(member.nick.as_deref());
    if !is_wanted || !reach.may_rename(member) {
        return None;
    }
    let locked = nickname::locked(member.shown_name());
    match nickname_and_voice::rename(guild_id, member.id(), Some(&locked), why).await {
        Ok(()) => Some(member.nick.clone()),
        Err(error) => {
            tracing::debug!(%error, guild_id, "cadenas non posé sur un membre en quarantaine");
            None
        }
    }
}

async fn save(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    entry: Entry<'_>,
    taken: Vec<String>,
    locked: Option<Option<String>>,
) -> Result<(), DbErr> {
    let is_locked = locked.is_some();
    let row = ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        sanction_id: Set(None),
        source: Set(entry.source.name().to_string()),
        role_ids: Set(Some(taken)),
        reason: Set(Some(entry.reason.to_string())),
        release_at: Set(entry.release_at),
        nick_locked: Set(is_locked),
        nick_before: Set(locked.flatten()),
        created_at: Set(now()),
    };
    // The roles taken first are the ones to give back, whoever puts them there again.
    let mut changed = vec![Column::Source, Column::Reason, Column::ReleaseAt];
    if is_locked {
        changed.extend([Column::NickLocked, Column::NickBefore]);
    }
    Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .update_columns(changed)
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(())
}
