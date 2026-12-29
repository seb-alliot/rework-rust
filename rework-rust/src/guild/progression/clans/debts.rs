//! The points a member owes: put at stake in a bet without having them, they
//! are taken from their next gains, before anything counts for their clan.
//!
//! Every write goes in the caller's transaction and holds the debt until its
//! end: two gains at once would otherwise repay the same points. The caller
//! tells of it once committed, with [`tell_changed`].
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;
use sea_query::{ExprTrait, OnConflict};

use crate::as_column;
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use entities_community_life::{
    clan_debt_snapshot as snapshot,
    clan_point_debt::{ActiveModel, Column, Entity},
};

/// What a member may owe at most.
const HIGHEST: i32 = 1_000_000;
/// What makes a debt.
pub const BET: &str = "BET";

/// How a gain is shared between a debt and the clan.
#[derive(Clone, Copy, Default)]
pub struct Settled {
    pub repaid: i64,
    /// What is left for the clan.
    pub credited: i64,
    /// Whether the member no longer owes anything.
    pub is_cleared: bool,
}

/// What the member owes, held until the transaction ends.
async fn held(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
) -> Result<Option<(String, i32)>, DbErr> {
    search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .columns([Column::Id, Column::Amount])
        .lock_exclusive()
        .into_tuple()
        .one(transaction)
        .await
}

/// Leaves the debt `id` at `amount`; it goes away at zero.
async fn leave(transaction: &DatabaseTransaction, id: &str, amount: i32) -> Result<(), DbErr> {
    if amount <= 0 {
        Entity::delete_by_id(id).exec(transaction).await?;
        return Ok(());
    }
    Entity::update_many()
        .set(ActiveModel {
            amount: Set(amount),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Takes from `gain` what the member owes.
pub(super) async fn repay(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    gain: i64,
) -> Result<Settled, DbErr> {
    let untouched = Settled {
        credited: gain,
        ..Settled::default()
    };
    if gain <= 0 {
        return Ok(untouched);
    }
    let Some((id, owed)) = held(transaction, data_id, user_id).await? else {
        return Ok(untouched);
    };
    if owed <= 0 {
        return Ok(untouched);
    }
    let repaid = Ord::min(gain, i64::from(owed));
    let left = i64::from(owed) - repaid;
    leave(transaction, &id, as_column(left)).await?;
    Ok(Settled {
        repaid,
        credited: gain - repaid,
        is_cleared: left == 0,
    })
}

/// Adds `amount` to what the member owes, up to a million; gives the whole
/// debt. [`tell_opened`] follows, once committed.
pub async fn open(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<i64, DbErr> {
    if amount <= 0 {
        let owed = held(transaction, data_id, user_id).await?;
        return Ok(owed.map_or(0, |(_, owed)| i64::from(owed)));
    }
    let amount = Ord::min(as_column(amount), HIGHEST);
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        amount: Set(amount),
        source: Set(BET.to_string()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let owed = Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(
                    Column::Amount,
                    Expr::col((Entity, Column::Amount)).add(amount),
                )
                .update_column(Column::UpdatedAt)
                .to_owned(),
        )
        .exec_with_returning(transaction)
        .await?;
    if owed.amount > HIGHEST {
        leave(transaction, &owed.id, HIGHEST).await?;
    }
    Ok(i64::from(Ord::min(owed.amount, HIGHEST)))
}

/// Takes `amount` off what the member owes, without any point in return: the
/// bet was called off. Gives what was really taken off.
pub async fn cancel(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<i64, DbErr> {
    let Some((id, owed)) = held(transaction, data_id, user_id).await? else {
        return Ok(0);
    };
    if amount <= 0 {
        return Ok(0);
    }
    let owed = i64::from(owed);
    let left = Ord::max(0, owed - amount);
    leave(transaction, &id, as_column(left)).await?;
    Ok(owed - left)
}

/// Keeps what everyone owes as the `season` ends, in place of what was kept of
/// it before: calling the end off gives it back. Taken before the debts are
/// cleared, if they are.
pub async fn keep_of_season(
    transaction: &DatabaseTransaction,
    data_id: &str,
    season: i32,
) -> Result<usize, DbErr> {
    let owed = search!(Entity => GuildId eq data_id, Amount gt 0)
        .into_select()
        .select_only()
        .columns([Column::UserId, Column::Amount, Column::Source])
        .into_tuple::<(String, i32, String)>()
        .all(transaction)
        .await?;
    snapshot::Entity::delete_many()
        .filter(snapshot::Column::GuildId.eq(data_id))
        .filter(snapshot::Column::Season.eq(season))
        .exec(transaction)
        .await?;
    let count = owed.len();
    if count > 0 {
        let rows = owed
            .into_iter()
            .map(|(user_id, amount, source)| snapshot::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.to_string()),
                season: Set(season),
                user_id: Set(user_id),
                amount: Set(amount),
                source: Set(source),
                ..Default::default()
            });
        snapshot::Entity::insert_many(rows)
            .on_conflict_do_nothing_on([
                snapshot::Column::GuildId,
                snapshot::Column::Season,
                snapshot::Column::UserId,
            ])
            .exec_without_returning(transaction)
            .await?;
    }
    Ok(count)
}

/// Puts back what everyone owed at the end of the `season`, in place of what
/// they owe now. `None`, and nothing changed, on a server where no debt was
/// ever kept: the season ended before they were.
pub async fn give_back_of_season(
    transaction: &DatabaseTransaction,
    data_id: &str,
    season: i32,
) -> Result<Option<usize>, DbErr> {
    let kept = search!(snapshot::Entity => GuildId eq data_id, Season eq season)
        .into_select()
        .select_only()
        .columns([
            snapshot::Column::UserId,
            snapshot::Column::Amount,
            snapshot::Column::Source,
        ])
        .into_tuple::<(String, i32, String)>()
        .all(transaction)
        .await?;
    if kept.is_empty() {
        let any = search!(snapshot::Entity => GuildId eq data_id)
            .into_select()
            .select_only()
            .column(snapshot::Column::Id)
            .into_tuple::<String>()
            .one(transaction)
            .await?;
        if any.is_none() {
            return Ok(None);
        }
    }
    clear_all(transaction, data_id).await?;
    let count = kept.len();
    if count > 0 {
        let rows = kept
            .into_iter()
            .map(|(user_id, amount, source)| ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.to_string()),
                user_id: Set(user_id),
                amount: Set(amount),
                source: Set(source),
                updated_at: Set(now()),
                ..Default::default()
            });
        Entity::insert_many(rows)
            .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
            .exec_without_returning(transaction)
            .await?;
    }
    Ok(Some(count))
}

/// Forgets what everyone owes.
pub async fn clear_all(transaction: &DatabaseTransaction, data_id: &str) -> Result<u64, DbErr> {
    let cleared = Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    Ok(cleared.rows_affected)
}

/// Drops what was kept of the seasons after `season`: called off, they never
/// happened.
pub async fn forget_after_season(
    transaction: &DatabaseTransaction,
    data_id: &str,
    season: i32,
) -> Result<u64, DbErr> {
    let dropped = snapshot::Entity::delete_many()
        .filter(snapshot::Column::GuildId.eq(data_id))
        .filter(snapshot::Column::Season.gt(season))
        .exec(transaction)
        .await?;
    Ok(dropped.rows_affected)
}

/// Tells the pages open that debts changed: they show them beside the bets.
pub fn tell_changed(guild_id: &str) {
    tell_pages(guild_id, live_updates::CLAN_BETS);
}

/// Tells of a debt [`open`] made.
pub fn tell_opened(guild_id: &str, user_id: &str, amount: i64, total: i64) {
    tell_changed(guild_id);
    let opened = BusinessEvent::ClanDebtOpened {
        user_id: user_id.to_string(),
        amount,
        total,
        source: BET,
    };
    announce(guild_id, &opened);
}
