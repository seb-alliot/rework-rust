//! A drop is over: everything was picked up, or its time has passed. Its message then says
//! who got it.
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{
    HANDLED_AT_ONCE, READ_AT_ONCE, feed_group, items,
    look::{self, Winners},
    server_of,
};
use base_database::db::now;
use base_discord::requests::messages::edit;
use base_web::response::Failure;
use entities_games::{
    drop::{ActiveModel, Column, Entity, Model},
    drop_claim,
};
use guild_core::language;
use guild_progression::clans::points_feed;

/// The winners the message names; the others are counted.
const MOST_NAMED: u64 = 20;

/// Closes the drops whose time has passed, the oldest first.
pub(super) async fn close_expired(
    engine: &AEngine,
    is_ours: fn(&str) -> bool,
) -> Result<(), DbErr> {
    let expired = search!(Entity => ClosedAt isnull, ExpiresAt lte now(), asc ExpiresAt)
        .limit(READ_AT_ONCE)
        .all(&engine.db)
        .await?;
    let ours = expired.iter().filter(|drop| is_ours(&drop.guild_id));
    for drop in ours.take(HANDLED_AT_ONCE) {
        if let Err(failure) = close_one(&engine.db, is_ours, drop).await {
            tracing::error!(?failure, drop_id = drop.id, "drop expiré non clos");
        }
    }
    Ok(())
}

async fn close_one(db: &ADb, is_ours: fn(&str) -> bool, drop: &Model) -> Result<(), Failure> {
    let guild_id = server_of(drop).await?;
    if is_ours(&guild_id) {
        let is_open = Condition::all().add(Column::ClosedAt.is_null());
        close(db, &guild_id, &drop.id, is_open).await?;
    }
    Ok(())
}

/// Closes a drop whose last place was taken. One given back meanwhile leaves it open.
pub async fn close_full(engine: &AEngine, guild_id: &str, drop: &Model) {
    let is_full = Condition::all()
        .add(Column::ClosedAt.is_null())
        .add(Column::ClaimCount.gte(drop.max_claims));
    if let Err(failure) = close(&engine.db, guild_id, &drop.id, is_full).await {
        tracing::error!(?failure, drop_id = drop.id, "drop complet non clos");
    }
}

/// Closes the drop if it `may_close`, for the first who asks.
async fn close(
    db: &ADb,
    guild_id: &str,
    drop_id: &str,
    may_close: Condition,
) -> Result<(), Failure> {
    let closed = Entity::update_many()
        .set(ActiveModel {
            closed_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(drop_id))
        .filter(may_close)
        .exec(db)
        .await?;
    if closed.rows_affected == 0 {
        return Ok(());
    }
    points_feed::release(db, guild_id, &feed_group(drop_id));
    write_if_over(db, guild_id, drop_id).await
}

/// Writes who got the drop on its message, once it is over: again when a place it named
/// wasn't paid in the end.
pub(super) async fn write_if_over(db: &ADb, guild_id: &str, drop_id: &str) -> Result<(), Failure> {
    let drop = Entity::find_by_id(drop_id).one(db).await?;
    let Some(drop) = drop.filter(|drop| drop.closed_at.is_some()) else {
        return Ok(());
    };
    let Some(message_id) = drop.message_id.as_deref() else {
        return Ok(());
    };
    let (winners, item, lang) = tokio::join!(
        winners_of(db, drop_id),
        items::label_of(db, &drop),
        language::spoken_on(db, guild_id),
    );
    let message = look::over(&drop, lang, item?.as_deref(), &winners?);
    if let Err(error) = edit(&drop.channel_id, message_id, &message).await {
        tracing::warn!(%error, drop_id, "message d'un drop terminé non réécrit");
    }
    Ok(())
}

/// Those paid, and those about to be.
async fn winners_of(db: &ADb, drop_id: &str) -> Result<Winners, DbErr> {
    let claims =
        || search!(drop_claim::Entity => DropId eq drop_id, AbandonedAt isnull, asc CreatedAt);
    let named = claims()
        .into_select()
        .select_only()
        .column(drop_claim::Column::UserId)
        .limit(MOST_NAMED)
        .into_tuple()
        .all(db);
    let (named, count) = tokio::try_join!(named, claims().count(db))?;
    Ok(Winners { named, count })
}
