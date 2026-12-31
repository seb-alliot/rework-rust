//! Giving XP to a member, taking it back, or setting it.
//!
//! The line of the member is held from its change to its new level: of two gains at once,
//! the second sees what the first reached, and a level is only climbed, and paid, once.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};
use sea_query::{ExprTrait, OnConflict};

use super::{
    LevelSettings,
    climbing::{self, Climb, CoinReward},
    daily_cap,
    reward_roles::follow_level_or_log,
};
use crate::{
    as_column,
    clans::winners_bonus::with_clan_bonus,
    coins,
    daily_gains::{self, Gained},
    is_running,
    quests::{self, Action, Objective},
};
use base_database::{data_server::data_server_of, db::now};
use entities_progression::member_level::{ActiveModel, Column, Entity, Model};

pub const LEVELING: &str = "leveling";
/// The most XP a member holds.
pub const HIGHEST_XP: i64 = 1_000_000_000;

/// How XP is given.
#[derive(Clone, Copy, Default)]
pub struct Given<'a> {
    /// Where the member gained it: a climb is announced there when the server
    /// chose no other place.
    pub channel_id: Option<&'a str>,
    /// Paid by a quest: it feeds none, or one that repeats would pay itself.
    pub by_quest: bool,
    /// Corrected by the staff: it isn't counted among what the member gained.
    pub by_staff: bool,
    /// Earned by writing or by being in voice: the server may limit it by day.
    pub by_activity: bool,
    /// The roles they have, when they are known: Discord is only asked for the member if
    /// these aren't the ones of their level.
    pub role_ids: Option<&'a [String]>,
}

/// What a member holds after a change.
#[derive(Clone, Copy)]
pub struct Reached {
    pub xp: i64,
    pub level: i64,
    /// The XP really given, once the bonus and the limit of the day applied; 0 for what
    /// isn't a gain.
    pub gained: i64,
}

/// Gives `amount` XP, more for who is in the winning clan of a server that
/// rewards it. Nothing on a server without levels.
pub async fn give(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    amount: i64,
    given: Given<'_>,
) -> Result<Option<Reached>, DbErr> {
    let db = &engine.db;
    if amount <= 0 || !is_running(db, guild_id, LEVELING).await? {
        return Ok(None);
    }
    let data_id = data_server_of(db, guild_id, Entity).await;
    let coin_data_id = coins::server_of(db, guild_id).await;
    let settings = LevelSettings::read(db, guild_id).await?;
    let amount = with_clan_bonus(db, guild_id, user_id, amount)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, guild_id, user_id, "bonus d'XP du clan vainqueur non appliqué");
            amount
        });
    let amount = Ord::min(amount, HIGHEST_XP);
    if amount <= 0 {
        return Ok(None);
    }
    let coins = climbing::coins_of_server(db, guild_id, &coin_data_id).await;

    let transaction = db.begin().await?;
    let amount = if given.by_activity {
        let cap = settings.daily_cap;
        daily_cap::allowed(&transaction, &data_id, user_id, amount, cap).await?
    } else {
        amount
    };
    if amount <= 0 {
        return Ok(None);
    }
    let row = ActiveModel {
        xp: Set(as_column(amount)),
        last_xp_gain: Set(now()),
        ..new_line(&data_id, user_id)
    };
    let line = Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(
                    Column::Xp,
                    Expr::col((Entity, Column::Xp)).add(as_column(amount)),
                )
                .update_column(Column::LastXpGain)
                .to_owned(),
        )
        .exec_with_returning(&transaction)
        .await?;
    let xp = Ord::min(i64::from(line.xp), HIGHEST_XP);
    let change = write(&transaction, &coin_data_id, &line, xp, &settings, coins).await?;
    transaction.commit().await?;

    if !given.by_staff {
        let gained = Gained {
            xp: amount,
            coins: change.coins.as_ref().map_or(0, |coins| coins.amount),
            ..Gained::default()
        };
        daily_gains::count(db, guild_id, user_id, gained).await;
    }
    if !given.by_quest {
        let action = Action {
            channel_id: given.channel_id.map(str::to_string),
            ..Action::default()
        };
        quests::track_in_background(
            engine,
            guild_id,
            user_id,
            Objective::XpEarned,
            amount,
            action,
        );
    }
    follow(engine, guild_id, user_id, change, &settings, given, true).await;
    Ok(Some(Reached {
        gained: amount,
        ..change_reached(xp, &settings)
    }))
}

/// Sets the whole XP of the member. The staff decides it: it gives no points
/// to their clan and isn't counted among what they gained.
pub async fn set(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    xp: i64,
    channel_id: Option<&str>,
) -> Result<Reached, DbErr> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let coin_data_id = coins::server_of(db, guild_id).await;
    let settings = LevelSettings::read(db, guild_id).await?;
    let coins = climbing::coins_of_server(db, guild_id, &coin_data_id).await;
    let xp = xp.clamp(0, HIGHEST_XP);

    let transaction = db.begin().await?;
    let row = ActiveModel {
        xp: Set(as_column(xp)),
        ..new_line(&data_id, user_id)
    };
    let line = Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .update_column(Column::Xp)
                .to_owned(),
        )
        .exec_with_returning(&transaction)
        .await?;
    let change = write(&transaction, &coin_data_id, &line, xp, &settings, coins).await?;
    transaction.commit().await?;

    let how = Given {
        channel_id,
        ..Given::default()
    };
    follow(engine, guild_id, user_id, change, &settings, how, false).await;
    Ok(change_reached(xp, &settings))
}

/// Takes `amount` XP back, down to zero. `None` for who never gained any.
pub async fn take(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<Option<Reached>, DbErr> {
    let db = &engine.db;
    if amount <= 0 {
        return Ok(None);
    }
    let data_id = data_server_of(db, guild_id, Entity).await;
    let settings = LevelSettings::read(db, guild_id).await?;

    let transaction = db.begin().await?;
    let line = search!(Entity => GuildId eq data_id.as_str(), UserId eq user_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(line) = line else {
        return Ok(None);
    };
    let xp = Ord::max(0, i64::from(line.xp) - amount);
    let level = settings.curve.level_of(xp);
    save(&transaction, &line, xp, level).await?;
    transaction.commit().await?;

    if level < i64::from(line.level) {
        follow_level_or_log(db, guild_id, (user_id, None), &settings, level).await;
    }
    Ok(Some(Reached {
        xp,
        level,
        gained: 0,
    }))
}

pub(super) fn new_line(data_id: &str, user_id: &str) -> ActiveModel {
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        level: Set(0),
        ..Default::default()
    }
}

fn change_reached(xp: i64, settings: &LevelSettings) -> Reached {
    Reached {
        xp,
        level: settings.curve.level_of(xp),
        gained: 0,
    }
}

/// The level a change moved the member from and to, and the coins it paid.
struct Change {
    from: i64,
    to: i64,
    coins: Option<CoinReward>,
}

/// Brings the line to `xp` and its level, with the coins of a climb: both are
/// saved, or none.
async fn write(
    transaction: &DatabaseTransaction,
    coin_data_id: &str,
    line: &Model,
    xp: i64,
    settings: &LevelSettings,
    coins: Option<CoinReward>,
) -> Result<Change, DbErr> {
    let from = i64::from(line.level);
    let to = settings.curve.level_of(xp);
    save(transaction, line, xp, to).await?;
    let coins = coins.filter(|_| to > from).map(|coins| CoinReward {
        amount: climbing::coins_for(to),
        ..coins
    });
    if let Some(coins) = &coins {
        coins::give(transaction, coin_data_id, &line.user_id, coins.amount).await?;
    }
    Ok(Change { from, to, coins })
}

async fn save(
    transaction: &DatabaseTransaction,
    line: &Model,
    xp: i64,
    level: i64,
) -> Result<(), DbErr> {
    if i64::from(line.xp) == xp && i64::from(line.level) == level {
        return Ok(());
    }
    Entity::update_many()
        .set(ActiveModel {
            xp: Set(as_column(xp)),
            level: Set(as_column(level)),
            ..Default::default()
        })
        .filter(Column::Id.eq(line.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(())
}

/// What a change leads to on Discord, once saved.
async fn follow(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    change: Change,
    settings: &LevelSettings,
    given: Given<'_>,
    feeds_clan: bool,
) {
    if change.to <= change.from {
        // The curve may have changed since their last gain: their roles follow.
        let member = (user_id, given.role_ids);
        follow_level_or_log(&engine.db, guild_id, member, settings, change.to).await;
        return;
    }
    let climb = Climb {
        from: change.from,
        to: change.to,
        coins: change.coins,
        channel_id: given.channel_id,
        feeds_clan,
    };
    climbing::follow(engine, guild_id, user_id, climb, settings).await;
}
