//! The points won with each level, spent on the numbers of a character.
use runique::prelude::*;
use sea_query::ExprTrait;

use base_database::db::now;
use entities_games::rpg_profile::{Column, Entity};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// A number a point raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Attack,
    Defense,
    Speed,
    MaxHealth,
}

impl Number {
    /// In the order they are shown in.
    pub const EACH: [Self; 4] = [Self::Attack, Self::Defense, Self::Speed, Self::MaxHealth];

    /// As the buttons name it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Attack => "attack",
            Self::Defense => "defense",
            Self::Speed => "speed",
            Self::MaxHealth => "maxHealth",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::EACH.into_iter().find(|number| number.key() == key)
    }

    const fn column(self) -> Column {
        match self {
            Self::Attack => Column::Attack,
            Self::Defense => Column::Defense,
            Self::Speed => Column::Speed,
            Self::MaxHealth => Column::MaxHealth,
        }
    }

    /// What a point adds: one of health wouldn't be worth it.
    const fn gain(self) -> i32 {
        match self {
            Self::MaxHealth => 8,
            _ => 1,
        }
    }
}

/// Spends a point; gives what it added, and how many are left.
pub async fn spend(player: &impl Playing, number: Number) -> Result<(i32, i32), Stopped> {
    let known = player.player().await?;
    if known.stat_points < 1 {
        let points = [("points", i64::from(known.stat_points))];
        return Err(Refusal::counting("rpg_err_stat_points_short", &points).into());
    }
    let gain = number.gain();
    let raised = |column: Column| (column, Expr::col(column).add(gain));
    let (column, value) = raised(number.column());
    let mut spent = Entity::update_many()
        .col_expr(Column::StatPoints, Expr::col(Column::StatPoints).sub(1))
        .col_expr(column, value)
        .col_expr(Column::UpdatedAt, Expr::value(now()));
    if number == Number::MaxHealth {
        // Health won is there at once, not after a rest.
        let (column, value) = raised(Column::Health);
        spent = spent.col_expr(column, value);
    }
    // Pressed twice, the same point isn't spent twice.
    let spent = spent
        .filter(Column::Id.eq(known.id))
        .filter(Column::StatPoints.gte(1))
        .exec(player.db())
        .await?;
    if spent.rows_affected == 0 {
        return Err(Refusal::of("rpg_err_stat_points_spent", &[]).into());
    }
    Ok((gain, known.stat_points - 1))
}
