//! Lifting the quarantine of a member.
use runique::{prelude::*, utils::aliases::ADb};

use super::{super::linked_accounts, nickname, of_member, settings_of};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    members::{nickname_and_voice, roles},
    rights::reach::BotReach,
    server_content::server,
};
use base_web::response::Failure;
use entities_protection::member_jail as jail;
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};
use guild_core::language;

#[derive(Clone, Copy)]
pub struct Release<'a> {
    /// What the sanction keeps of its end.
    pub note: &'a str,
    /// The bot's usual words when `None`.
    pub reason_on_discord: Option<&'a str>,
}

/// Takes the role back, gives the member theirs, closes the sanction and frees the
/// linked accounts held by the same one. `false` for a member who wasn't there.
pub async fn release(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    release: Release<'_>,
) -> Result<bool, Failure> {
    let Some(held) = release_one(db, guild_id, data_id, user_id, release).await? else {
        return Ok(false);
    };
    if let Some(sanction_id) = &held.sanction_id {
        let group_id = search!(sanction::Entity => Id eq sanction_id.as_str())
            .into_select()
            .select_only()
            .column(sanction::Column::GroupId)
            .into_tuple::<Option<String>>()
            .one(db)
            .await?
            .flatten();
        if let Some(group_id) = group_id {
            linked_accounts::lift(db, guild_id, data_id, &group_id, release.note).await?;
        }
    }
    tell_pages(guild_id, live_updates::SANCTIONS);
    Ok(true)
}

/// [`release`] of this account alone; gives the quarantine that held it.
pub(crate) async fn release_one(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    release: Release<'_>,
) -> Result<Option<jail::Model>, Failure> {
    let Some(held) = of_member(db, data_id, user_id).await? else {
        return Ok(None);
    };
    free_on_discord(db, guild_id, &held, release).await?;

    jail::Entity::delete_many()
        .filter(jail::Column::GuildId.eq(data_id))
        .filter(jail::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    let closed = sanction::ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        resolution_note: Set(Some(release.note.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut closing = sanction::Entity::update_many()
        .set(closed)
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::TargetUserId.eq(user_id))
        .filter(sanction::Column::Kind.eq(SanctionType::Jail))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active));
    if let Some(sanction_id) = &held.sanction_id {
        closing = closing.filter(sanction::Column::Id.eq(sanction_id.as_str()));
    }
    closing.exec(db).await?;
    Ok(Some(held))
}

/// A member who left has nothing to get back. Roles Discord refuses to give back don't
/// keep the member in quarantine.
async fn free_on_discord(
    db: &ADb,
    guild_id: &str,
    held: &jail::Model,
    release: Release<'_>,
) -> Result<(), Failure> {
    let user_id = held.user_id.as_str();
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        return Ok(());
    };
    let jail_role = settings_of(db, guild_id).await?.role_id;
    let kept = held.role_ids.as_deref().unwrap_or_default();
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    let reach = BotReach::with_roles(guild_id, &kept).await?;

    let mut given: Vec<&str> = member
        .role_ids()
        .filter(|id| Some(*id) != jail_role.as_deref())
        .collect();
    for role_id in kept {
        if reach.may_give(role_id) && !given.contains(&role_id) {
            given.push(role_id);
        }
    }
    let usual;
    let why = match release.reason_on_discord {
        Some(why) => why,
        None => {
            let lang = language::spoken_on(db, guild_id).await;
            usual = lang.get("bot.x7_jail_reason_release");
            &usual
        }
    };
    if let Err(error) = roles::set_all(guild_id, user_id, &given, why).await {
        tracing::warn!(%error, guild_id, user_id, "rôles non rendus après une quarantaine");
    }
    if held.nick_locked && nickname::is_locked(member.nick.as_deref()) {
        let before = held.nick_before.as_deref();
        if let Err(error) = nickname_and_voice::rename(guild_id, user_id, before, why).await {
            tracing::debug!(%error, guild_id, "cadenas non retiré après une quarantaine");
        }
    }
    Ok(())
}
