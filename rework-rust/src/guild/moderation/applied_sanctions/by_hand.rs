//! What a moderator did to a member from Discord itself: already done there, it is only
//! written in the record, with what follows a sanction.
// Bot: moderation.module.ts, and sanctionService.ts for `registerObservedTimeoutSanction`
// and `resolveActiveTimeoutSanction`.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{
    Deed, Order, Person, Reach,
    ends::{ended, given_on},
    follow_ups::report,
    record, record_done, renewed_at,
};
use base_bot::told::{
    business_events::announce,
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use entities_sanctions::sanction::{
    ActiveModel, Column, Entity, Model, SanctionStatus, SanctionType,
};
use guild_core::network::data_server_of;

/// What Discord says was done.
#[derive(Clone, Copy, Debug)]
pub enum Done {
    Kicked,
    Banned,
    SilencedUntil(NaiveDateTime),
    /// Their silence was lifted.
    Unsilenced,
}

/// Writes what the `moderator` did to the `target`. Told twice of the same, it is written
/// once.
pub async fn keep(
    db: &ADb,
    guild_id: &str,
    (target, moderator): (&Person, &Person),
    reason: &str,
    done: Done,
) -> Result<(), DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let order = Order {
        guild_id,
        target,
        moderator,
        reason,
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    let deed = match done {
        Done::Kicked => Deed::Kick,
        Done::Banned => Deed::Ban {
            lasts: None,
            erased_seconds: 0,
        },
        Done::SilencedUntil(until) => return silenced(db, &data_id, order, until).await,
        Done::Unsilenced => return unsilenced(db, &data_id, order).await,
    };
    record_done(db, &data_id, order, deed, &record::kind_of(deed)).await;
    Ok(())
}

/// Goes no further than the member, nor in the journal of the server, unlike a silence
/// asked of the bot.
async fn silenced(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    until: NaiveDateTime,
) -> Result<(), DbErr> {
    let at = now();
    let lasts = Ord::max(until - at, TimeDelta::seconds(1));
    if let Some(given) = record::just_given(db, data_id, order, &SanctionType::Timeout).await? {
        return follow_change(db, &given, until, lasts).await;
    }
    let mut row = record::as_row(data_id, order, Deed::TimeOut { lasts }, at);
    row.resolution_note = Set(Some("Timeout observé et synchronisé.".to_string()));
    let given = row.insert(db).await?;

    let guild_id = order.guild_id;
    announce(guild_id, &record::applied(&given));
    tell_pages(guild_id, live_updates::SANCTIONS);
    if let Err(error) = record::count(db, guild_id, &given.kind).await {
        tracing::warn!(%error, guild_id, "silence non compté");
    }
    report::open(db, data_id, order, &given).await;
    Ok(())
}

/// The moderator changed the silence they had just given: left with its first end, the bot
/// would lift the new one too early.
async fn follow_change(
    db: &ADb,
    given: &Model,
    until: NaiveDateTime,
    lasts: TimeDelta,
) -> Result<(), DbErr> {
    let same = given
        .expires_at
        .is_some_and(|end| (end - until).abs() < TimeDelta::seconds(1));
    if same && given.status == SanctionStatus::Active {
        return Ok(());
    }
    let changed = ActiveModel {
        status: Set(SanctionStatus::Active),
        duration_seconds: Set(i32::try_from(lasts.num_seconds()).ok()),
        expires_at: Set(Some(until)),
        next_action_at: Set(Some(renewed_at(now(), lasts))),
        resolved_at: Set(None),
        resolution_note: Set(Some("Timeout observé et synchronisé.".to_string())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(changed)
        .filter(Column::Id.eq(given.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}

/// Closes the silences the member was under on this server.
async fn unsilenced(db: &ADb, data_id: &str, order: Order<'_>) -> Result<(), DbErr> {
    let closed = ended(SanctionStatus::Resolved, order.reason);
    let done = Entity::update_many()
        .set(closed)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::TargetUserId.eq(order.target.id.as_str()))
        .filter(Column::Kind.eq(SanctionType::Timeout))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .filter(given_on([order.guild_id]))
        .exec(db)
        .await?;
    if done.rows_affected > 0 {
        tell_pages(order.guild_id, live_updates::SANCTIONS);
    }
    Ok(())
}
