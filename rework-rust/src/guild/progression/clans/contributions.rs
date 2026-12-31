//! What a member brings to a clan in a season. Every point goes through
//! [`credit_in`], which first repays what the member owes.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use sea_query::{ExprTrait, OnConflict};

use super::{
    debts,
    points_feed::{self, Group, Movement},
};
use crate::as_column;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{data_server::data_server, db::now};
use entities_community_life::{
    clan_contribution_event as event,
    clan_member_contribution::{ActiveModel, Column, Entity},
};

/// What a line may hold, below what the column can.
pub const MOST_POINTS: i64 = 2_000_000_000;
/// What is added at once at most: a full line and this still fit the column.
const LARGEST_STEP: i64 = i32::MAX as i64 - MOST_POINTS;

/// Where points come from, as the journal of the clans names it.
pub mod source {
    pub const XP: &str = "XP";
    pub const ADMIN: &str = "ADMIN";
    pub const BET: &str = "BET";
    pub const DEBT: &str = "DEBT";
    pub const DROP: &str = "DROP";
    pub const RPG_BOSS: &str = "RPG_BOSS";
    pub const RPG_MOB: &str = "RPG_MOB";
    pub const RPG_ITEM: &str = "RPG_ITEM";
    pub const RPG_RAID: &str = "RPG_RAID";
    pub const RPG_QUEST: &str = "RPG_QUEST";
    pub const RPG_FIRST_KILL: &str = "RPG_FIRST_KILL";
    pub const RPG_FISHBOOK: &str = "RPG_FISHBOOK";
    pub const RPG_TOWER: &str = "RPG_TOWER";
    pub const RPG_TOWER_CLAN: &str = "RPG_TOWER_CLAN";
    /// The bonus of the best bettors of a season, first to third.
    pub const BET_PODIUM: [&str; 3] = ["BET_TOP1", "BET_TOP2", "BET_TOP3"];
}

/// Points to add to a line, or to take off when negative.
#[derive(Clone, Copy)]
pub struct Points<'a> {
    pub clan_id: &'a str,
    /// The account the points go to: [`super::main_account`].
    pub user_id: &'a str,
    pub season: i32,
    pub amount: i64,
    /// For who holds the points of a whole clan: the line may go below zero, and
    /// is created to take points off.
    pub may_go_below_zero: bool,
    /// The points are given back, not gained: they repay nothing.
    pub skips_debt: bool,
}

impl<'a> Points<'a> {
    /// A usual gain, or a usual loss.
    pub fn new(clan_id: &'a str, user_id: &'a str, season: i32, amount: i64) -> Self {
        Self {
            clan_id,
            user_id,
            season,
            amount,
            may_go_below_zero: false,
            skips_debt: false,
        }
    }
}

/// What became of the points.
#[derive(Clone, Copy, Default)]
pub struct Credited {
    /// What the line really gained or lost.
    pub granted: i64,
    pub debt_repaid: i64,
    debt_cleared: bool,
    /// What the line holds now; `None` when it wasn't touched.
    pub total: Option<i64>,
}

/// Adds the points in the caller's transaction, with a line of the journal for
/// what repaid a debt. [`tell_credited`] follows, once committed.
pub async fn credit_in(
    transaction: &DatabaseTransaction,
    data_id: &str,
    points: Points<'_>,
) -> Result<Credited, DbErr> {
    let mut amount = points.amount;
    if amount == 0 {
        return Ok(Credited::default());
    }
    let mut credited = Credited::default();
    if amount > 0 && !points.skips_debt {
        let settled = debts::repay(transaction, data_id, points.user_id, amount).await?;
        amount = settled.credited;
        credited.debt_repaid = settled.repaid;
        credited.debt_cleared = settled.is_cleared;
        if settled.repaid > 0 {
            let line = Line {
                clan_id: points.clan_id,
                user_id: points.user_id,
                amount: -settled.repaid,
                source: source::DEBT,
                season: points.season,
                credit: 0,
            };
            write_line(transaction, data_id, &line).await?;
        }
        if amount == 0 {
            return Ok(credited);
        }
    }

    // A loss takes nothing from who has no line: it would only add a
    // participant without points to the rankings.
    if amount < 0 && !points.may_go_below_zero {
        let known = search!(Entity =>
            GuildId eq data_id, ClanId eq points.clan_id, UserId eq points.user_id,
            Season eq points.season)
        .into_select()
        .select_only()
        .column(Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(transaction)
        .await?;
        if known.is_none() {
            return Ok(credited);
        }
    }

    let step = as_column(amount.clamp(-LARGEST_STEP, LARGEST_STEP));
    let lowest = if points.may_go_below_zero {
        -MOST_POINTS
    } else {
        0
    };
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        clan_id: Set(points.clan_id.to_string()),
        user_id: Set(points.user_id.to_string()),
        season: Set(points.season),
        xp: Set(step),
        updated_at: Set(now()),
        ..Default::default()
    };
    let line = Entity::insert(row)
        .on_conflict(
            OnConflict::columns([
                Column::GuildId,
                Column::ClanId,
                Column::UserId,
                Column::Season,
            ])
            .value(Column::Xp, Expr::col((Entity, Column::Xp)).add(step))
            .update_column(Column::UpdatedAt)
            .to_owned(),
        )
        .exec_with_returning(transaction)
        .await?;

    // The line is held since it was written: nobody adds to it in between.
    let reached = i64::from(line.xp);
    let bounded = reached.clamp(lowest, MOST_POINTS);
    if bounded != reached {
        Entity::update_many()
            .set(ActiveModel {
                xp: Set(as_column(bounded)),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(Column::Id.eq(line.id.as_str()))
            .exec(transaction)
            .await?;
    }
    credited.granted = i64::from(step) - (reached - bounded);
    credited.total = Some(bounded);
    Ok(credited)
}

/// Tells what [`credit_in`] did besides the points: a debt repaid, in part or in full.
pub fn tell_credited(db: &ADb, guild_id: &str, points: Points<'_>, credited: &Credited) {
    if credited.debt_repaid <= 0 {
        return;
    }
    let movement = Movement {
        clan_id: points.clan_id.to_string(),
        user_id: points.user_id.to_string(),
        amount: -credited.debt_repaid,
        source: source::DEBT,
        credit: 0,
    };
    points_feed::queue(db, guild_id, movement, None);
    debts::tell_changed(guild_id);
    if credited.debt_cleared {
        let cleared = BusinessEvent::ClanDebtCleared {
            user_id: points.user_id.to_string(),
            repaid: credited.debt_repaid,
        };
        announce(guild_id, &cleared);
    }
}

/// A line of the journal of the clans.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub clan_id: &'a str,
    pub user_id: &'a str,
    pub amount: i64,
    pub source: &'static str,
    pub season: i32,
    /// The part of a stake the member didn't have; it moved no score.
    pub credit: i64,
}

/// Writes the line; one that says nothing isn't.
pub async fn write_line<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    line: &Line<'_>,
) -> Result<(), DbErr> {
    let credit = (line.credit > 0).then(|| as_column(line.credit));
    if line.amount == 0 && credit.is_none() {
        return Ok(());
    }
    let row = event::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        clan_id: Set(line.clan_id.to_string()),
        user_id: Set(line.user_id.to_string()),
        amount: Set(as_column(line.amount)),
        source: Set(line.source.to_string()),
        credit: Set(credit),
        season: Set(line.season),
        ..Default::default()
    };
    event::Entity::insert(row)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Shows the line in the channel that follows the points, with those of the same few seconds.
pub fn relay(db: &ADb, guild_id: &str, line: &Line<'_>, group: Option<&Group>) {
    if line.amount == 0 && line.credit <= 0 {
        return;
    }
    let movement = Movement {
        clan_id: line.clan_id.to_string(),
        user_id: line.user_id.to_string(),
        amount: line.amount,
        source: line.source,
        credit: Ord::max(0, line.credit),
    };
    points_feed::queue(db, guild_id, movement, group);
}

/// Adds the points and their line of the journal in one go, then tells of
/// them. `written` is the amount the line shows for what was credited.
pub async fn credit(
    db: &ADb,
    guild_id: &str,
    points: Points<'_>,
    from: &'static str,
    written: impl FnOnce(&Credited) -> i64,
    group: Option<&Group>,
) -> Result<Credited, DbErr> {
    let (credited, line) = credit_unshown(db, guild_id, points, from, written).await?;
    relay(db, guild_id, &line, group);
    Ok(credited)
}

/// [`credit`], for who tells of the points in a message of their own. Gives the line written.
pub async fn credit_unshown<'a>(
    db: &ADb,
    guild_id: &str,
    points: Points<'a>,
    from: &'static str,
    written: impl FnOnce(&Credited) -> i64,
) -> Result<(Credited, Line<'a>), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    let credited = credit_in(&transaction, &data_id, points).await?;
    let line = Line {
        clan_id: points.clan_id,
        user_id: points.user_id,
        amount: written(&credited),
        source: from,
        season: points.season,
        credit: 0,
    };
    write_line(&transaction, &data_id, &line).await?;
    transaction.commit().await?;
    tell_credited(db, guild_id, points, &credited);
    Ok((credited, line))
}
