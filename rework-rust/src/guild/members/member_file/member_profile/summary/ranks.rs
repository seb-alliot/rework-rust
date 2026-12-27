//! Where a member stands on the server, by their XP and by their money.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;
use sea_query::ExprTrait;

use entities_games::rpg_profile as wallet;
use entities_progression::member_level as level;

/// The level of a member, and their place by XP.
#[derive(Serialize)]
pub(super) struct Level {
    level: i32,
    xp: i32,
    rank: u64,
}

/// The money of a member, and their place by it.
#[derive(Serialize)]
pub(super) struct Money {
    balance: i32,
    rank: u64,
}

/// `None` for a member without a level.
pub(super) async fn level(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<Level>, DbErr> {
    let of_member = || {
        level::Entity::find()
            .select_only()
            .filter(level::Column::GuildId.eq(data_id))
            .filter(level::Column::UserId.eq(user_id))
    };
    let reached = of_member()
        .columns([level::Column::Level, level::Column::Xp])
        .into_tuple::<(i32, i32)>()
        .one(db);
    let own_xp = of_member().column(level::Column::Xp).into_query();
    let ahead = level::Entity::find()
        .filter(level::Column::GuildId.eq(data_id))
        .filter(ExprTrait::gt(Expr::col(level::Column::Xp), own_xp))
        .count(db);
    let (reached, ahead) = tokio::try_join!(reached, ahead)?;
    Ok(reached.map(|(level, xp)| Level {
        level,
        xp,
        rank: ahead + 1,
    }))
}

/// `None` for a member who never had money.
pub(super) async fn economy(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<Money>, DbErr> {
    let own_balance = || {
        wallet::Entity::find()
            .select_only()
            .column(wallet::Column::Balance)
            .filter(wallet::Column::GuildId.eq(data_id))
            .filter(wallet::Column::UserId.eq(user_id))
    };
    let balance = own_balance().into_tuple::<i32>().one(db);
    let ahead = wallet::Entity::find()
        .filter(wallet::Column::GuildId.eq(data_id))
        .filter(ExprTrait::gt(
            Expr::col(wallet::Column::Balance),
            own_balance().into_query(),
        ))
        .count(db);
    let (balance, ahead) = tokio::try_join!(balance, ahead)?;
    Ok(balance.map(|balance| Money {
        balance,
        rank: ahead + 1,
    }))
}
