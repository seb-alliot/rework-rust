//! Lifting the sanction of a group from all its accounts.
use runique::prelude::*;

use super::super::jail::{self, Release, release_one};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    members::{bans, sanctions},
    server_content::server,
};
use base_locks::turns::wait_for_turn;
use base_web::response::Failure;
use entities_sanctions::sanction::{
    ActiveModel, Column, Entity, Model, SanctionStatus, SanctionType,
};

use guild_core::{language, network::data_server_of};

/// The sanction of one of these `kinds` was lifted from `user_id`: that of their other
/// accounts goes too.
pub async fn lift_group_of(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    kinds: &[SanctionType],
) -> Result<(), Failure> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let latest = search!(Entity =>
        GuildId eq data_id.as_str(), TargetUserId eq user_id, ArchivedAt isnull,
        desc CreatedAt)
    .filter(Column::Kind.is_in(kinds.iter().cloned()))
    .first(db)
    .await?;
    let Some(group_id) = latest.and_then(|latest| latest.group_id) else {
        return Ok(());
    };
    // Each account lifted here is heard of in turn: by then nothing runs any more.
    let _turn = wait_for_turn(format!("lift:{guild_id}:{group_id}")).await;
    let note = language::chosen(db, guild_id).await.get("bot.ls_lift_note");
    lift(db, guild_id, &data_id, &group_id, &note).await?;
    Ok(())
}

/// Lifts what still runs of the group and says for how many accounts. Those Discord
/// refused still run: asked for again, only they are left.
pub(crate) async fn lift(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    group_id: &str,
    note: &str,
) -> Result<u64, Failure> {
    let copies = search!(Entity => GuildId eq data_id, GroupId eq group_id)
        .all(db)
        .await?;
    if copies.is_empty() {
        return Ok(0);
    }
    let mut lifted = 0;
    let mut settled: Vec<&str> = Vec::with_capacity(copies.len());
    for copy in &copies {
        match lift_one(db, guild_id, data_id, copy, note).await {
            Ok(is_lifted) => {
                lifted += u64::from(is_lifted);
                settled.push(&copy.id);
            }
            Err(error) => {
                tracing::warn!(
                    ?error,
                    guild_id,
                    sanction = copy.id,
                    "sanction de groupe non levée"
                );
            }
        }
    }
    let closed = ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        resolution_note: Set(Some(note.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(closed)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Id.is_in(settled))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .exec(db)
        .await?;
    tell_pages(guild_id, live_updates::SANCTIONS);
    Ok(lifted)
}

/// `true` when there was something to lift on Discord.
pub(crate) async fn lift_one(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    copy: &Model,
    note: &str,
) -> Result<bool, Failure> {
    let user_id = copy.target_user_id.as_str();
    let runs = matches!(copy.status, SanctionStatus::Active);
    match copy.kind {
        SanctionType::Ban | SanctionType::TempBan => {
            let is_banned = bans::of(guild_id, user_id).await?.is_some();
            if is_banned {
                sanctions::unban(guild_id, user_id, note).await?;
            }
            Ok(is_banned)
        }
        SanctionType::Timeout if runs => {
            let member = server::ask_member(guild_id, user_id).await?;
            if member.is_some_and(|member| member.is_silenced()) {
                sanctions::time_out(guild_id, user_id, None, note).await?;
            }
            Ok(true)
        }
        SanctionType::Jail if runs => {
            let held = jail::of_member(db, data_id, user_id).await?;
            let is_by_this = held.is_some_and(|held| {
                held.sanction_id
                    .is_none_or(|sanction_id| sanction_id == copy.id)
            });
            if is_by_this {
                let release = Release {
                    note,
                    reason_on_discord: Some(note),
                };
                release_one(db, guild_id, data_id, user_id, release).await?;
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}
