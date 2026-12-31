//! The health and the energy that come back with time (`getOrCreateRpgProfile` of
//! `economyService.ts`).
use runique::chrono::SubsecRound;
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::{ExprTrait, Func, OnConflict};

use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{ActiveModel, Column, Entity, Model},
};

const HEALTH_PER_HOUR: i32 = 5;
const HOUR_MS: i128 = 3_600_000;
/// Nothing is written more often than that for a player.
const LEAST_WAIT_MS: i64 = 360_000;

pub(super) async fn recovered(
    db: &ADb,
    settings: &Settings,
    user_id: &str,
) -> Result<Model, DbErr> {
    let data_id = settings.guild_id.as_str();
    let known = search!(Entity => GuildId eq data_id, UserId eq user_id);
    match known.first(db).await? {
        Some(player) => with_recovery(db, settings, player).await,
        None => created(db, data_id, user_id).await,
    }
}

async fn created(db: &ADb, data_id: &str, user_id: &str) -> Result<Model, DbErr> {
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        last_energy_tick: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    // Two first clicks at once: both get the same character.
    Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .update_column(Column::UpdatedAt)
                .to_owned(),
        )
        .exec_with_returning(db)
        .await
}

/// What came back between two instants, counted on a clock that never starts again: the
/// parts of a point left over at one reading aren't lost for the next.
fn regained(from_ms: i64, to_ms: i64, per_hour: i32) -> i32 {
    let points = |at: i64| (i128::from(at) * i128::from(per_hour)).div_euclid(HOUR_MS);
    let regained = Ord::max(0, points(to_ms) - points(from_ms));
    i32::try_from(regained).unwrap_or(i32::MAX)
}

async fn with_recovery(db: &ADb, settings: &Settings, player: Model) -> Result<Model, DbErr> {
    // As precise as the database keeps it.
    let at = now().trunc_subsecs(3);
    let since = player.last_energy_tick.unwrap_or(player.updated_at);
    let from = since.and_utc().timestamp_millis();
    let to = at.and_utc().timestamp_millis();
    if to - from < LEAST_WAIT_MS {
        return Ok(player);
    }
    let health = regained(from, to, HEALTH_PER_HOUR);
    let energy = regained(from, to, settings.energy_recovery_per_hour);
    if health == 0 && energy == 0 && player.energy >= 0 {
        return Ok(player);
    }

    // Added to what the row holds, and only when nobody did since: a potion drunk
    // meanwhile stays.
    let health = Ord::min(health, Ord::max(0, player.max_health));
    let own = Expr::expr(Func::greatest([
        Expr::col(Column::BonusMaxEnergy),
        Expr::val(0),
    ]));
    let most_energy = own.add(settings.max_energy);
    let most = settings
        .max_energy
        .saturating_add(Ord::max(0, player.bonus_max_energy));
    let energy = Ord::min(energy, Ord::max(0, most));
    let held = Expr::expr(Func::greatest([Expr::col(Column::Energy), Expr::val(0)]));
    let energy = Expr::expr(Func::least([most_energy, held.add(energy)]));
    let healed = Expr::expr(Func::least([
        Expr::col(Column::MaxHealth),
        Expr::col(Column::Health).add(health),
    ]));
    let unmoved = match player.last_energy_tick {
        Some(tick) => Column::LastEnergyTick.eq(tick),
        None => Column::LastEnergyTick.is_null(),
    };
    let written = Entity::update_many()
        .col_expr(
            Column::Health,
            Expr::expr(Func::greatest([Expr::col(Column::Health), healed])),
        )
        .col_expr(
            Column::Energy,
            Expr::expr(Func::greatest([Expr::val(0), energy])),
        )
        .col_expr(Column::LastEnergyTick, Expr::value(at))
        .filter(
            Condition::all()
                .add(Column::Id.eq(player.id.as_str()))
                .add(unmoved),
        )
        .exec_with_returning(db)
        .await?;
    Ok(written.into_iter().next().unwrap_or(player))
}
