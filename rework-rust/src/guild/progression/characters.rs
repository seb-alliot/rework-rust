//! The RPG character of a member and their guild in the game: the experience
//! they gain, and the levels it climbs.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use sea_query::{ExprTrait, OnConflict};

use crate::{as_column, game_rules, worth::Belongings};
use base_database::{
    data_server::data_server_of,
    db::{now, read_column},
};
use entities_games::{
    economy_config, rpg_guild,
    rpg_profile::{ActiveModel, Column, Entity},
};

/// The levels climbed at once at most, whatever a broken line holds.
const MOST_CLIMBED: i32 = 100;
const HEALTH_PER_LEVEL: i32 = 8;
const USUAL_POINTS_PER_LEVEL: i32 = 3;

/// The experience a character needs to leave `level`.
pub fn xp_to_leave(level: i32) -> i32 {
    level.saturating_mul(100)
}

/// The experience a guild of the game needs to leave `level`.
pub fn guild_xp_to_leave(level: i32) -> i32 {
    Ord::max(1, level).saturating_mul(1000)
}

/// Adds coins and experience to the character of the member, created when they
/// have none, and climbs the levels it reaches. Gives the new level when there
/// is one. In the transaction of what earns them.
pub async fn earn(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    coins: i64,
    xp: i64,
) -> Result<Option<i32>, DbErr> {
    let (coins, xp) = (as_column(coins), as_column(xp));
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        balance: Set(coins),
        xp: Set(xp),
        last_energy_tick: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(
                    Column::Balance,
                    Expr::col((Entity, Column::Balance)).add(coins),
                )
                .value(Column::Xp, Expr::col((Entity, Column::Xp)).add(xp))
                .update_column(Column::UpdatedAt)
                .to_owned(),
        )
        .exec_without_returning(transaction)
        .await?;
    climb(transaction, data_id, user_id).await
}

/// Climbs every level the character has the experience for: more health, a
/// point of each statistic, and points to spend. The character is held
/// meanwhile, so that no level is climbed twice.
pub async fn climb(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
) -> Result<Option<i32>, DbErr> {
    let character = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .columns([Column::Id, Column::Level, Column::Xp])
        .lock_exclusive()
        .into_tuple::<(String, i32, i32)>()
        .one(transaction)
        .await?;
    let Some((id, from, xp)) = character else {
        return Ok(None);
    };
    let (mut level, mut left) = (from, xp);
    while left >= xp_to_leave(level) && level - from < MOST_CLIMBED {
        left -= xp_to_leave(level);
        level += 1;
    }
    let climbed = level - from;
    if climbed == 0 {
        return Ok(None);
    }

    let settings = economy_config::Entity::find_by_id(data_id)
        .one(transaction)
        .await?;
    let points = settings
        .as_ref()
        .map_or(USUAL_POINTS_PER_LEVEL, |settings| {
            game_rules::in_place(settings, "statPointsPerLevel")
        });
    let more = |column: Column, amount: i32| (column, Expr::col(column).add(amount));
    let mut change = Entity::update_many()
        .col_expr(Column::Level, Expr::value(level))
        .col_expr(Column::Xp, Expr::value(left))
        .col_expr(Column::UpdatedAt, Expr::value(now()));
    let health = climbed * HEALTH_PER_LEVEL;
    for (column, more) in [
        more(Column::MaxHealth, health),
        more(Column::Attack, climbed),
        more(Column::Defense, climbed),
        more(Column::Speed, climbed),
        more(Column::StatPoints, points * climbed),
        more(Column::SkillPoints, climbed),
    ] {
        change = change.col_expr(column, more);
    }
    change
        .filter(Column::Id.eq(id.as_str()))
        .exec(transaction)
        .await?;
    heal(transaction, settings.as_ref(), &id).await?;
    Ok(Some(level))
}

/// A climb heals the character: up to what they are worth with everything they
/// wear and learnt, more than the `max_health` written on their line. Read once
/// they climbed, since a level may open a slot.
async fn heal(
    transaction: &DatabaseTransaction,
    settings: Option<&economy_config::Model>,
    id: &str,
) -> Result<(), DbErr> {
    let player = Entity::find_by_id(id).one(transaction).await?;
    let Some(player) = player else {
        return Ok(());
    };
    let players = [player];
    let [player] = &players;
    let health = match settings {
        // Whole and far below the limit of an i32.
        Some(settings) => {
            let belongings = Belongings::of(transaction, settings, &players).await?;
            belongings.statistics_of(player).max_health as i32
        }
        None => player.max_health,
    };
    Entity::update_many()
        .col_expr(Column::Health, Expr::value(health))
        .filter(Column::Id.eq(id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Gives experience to a guild of the game, and climbs the levels it reaches.
/// Gives its level; `None` when it was dissolved meanwhile.
pub async fn give_to_guild(
    db: &ADb,
    rpg_guild_id: &str,
    amount: i64,
) -> Result<Option<i32>, DbErr> {
    if amount <= 0 {
        return Ok(None);
    }
    let transaction = db.begin().await?;
    let level = give_to_guild_in(&transaction, rpg_guild_id, amount).await?;
    transaction.commit().await?;
    Ok(level)
}

/// The same, with what gives it.
pub async fn give_to_guild_in(
    transaction: &DatabaseTransaction,
    rpg_guild_id: &str,
    amount: i64,
) -> Result<Option<i32>, DbErr> {
    let held = rpg_guild::Entity::find_by_id(rpg_guild_id)
        .select_only()
        .columns([rpg_guild::Column::Level, rpg_guild::Column::Xp])
        .lock_exclusive()
        .into_tuple::<(i32, i32)>()
        .one(transaction)
        .await?;
    let Some((level, xp)) = held else {
        return Ok(None);
    };
    let mut level = Ord::max(1, level);
    let mut xp = as_column(i64::from(Ord::max(0, xp)) + amount);
    while xp >= guild_xp_to_leave(level) {
        xp -= guild_xp_to_leave(level);
        level += 1;
    }
    rpg_guild::Entity::update_many()
        .set(rpg_guild::ActiveModel {
            level: Set(level),
            xp: Set(xp),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(rpg_guild::Column::Id.eq(rpg_guild_id))
        .exec(transaction)
        .await?;
    Ok(Some(level))
}

/// Whether the teams of the game are its own guilds, and whether they are
/// opened; the clans of the server otherwise.
pub(crate) struct TeamsInForce {
    pub are_guilds: bool,
    pub guilds_opened: bool,
}

impl TeamsInForce {
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let data_id = data_server_of(db, guild_id, economy_config::Entity).await;
        let owner = (economy_config::Column::GuildId, data_id.as_str());
        let mode = read_column::<economy_config::Entity, String>(
            db,
            economy_config::Column::RaidTeamMode,
            owner,
        );
        let opened = read_column::<economy_config::Entity, bool>(
            db,
            economy_config::Column::GuildsEnabled,
            owner,
        );
        let (mode, opened) = tokio::try_join!(mode, opened)?;
        Ok(Self {
            are_guilds: mode.as_deref() == Some(GUILDS),
            guilds_opened: opened == Some(true),
        })
    }
}

/// How the teams made of the guilds of the game are named.
pub const GUILDS: &str = "RPG_GUILD";
