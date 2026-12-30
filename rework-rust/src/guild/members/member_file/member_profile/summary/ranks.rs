//! Where a member stands on the server, by their XP and by their money.
use runique::prelude::*;
use runique::sea_orm::QueryTrait;
use sea_query::ExprTrait;

use base_database::data_server::data_server_of;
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
pub(super) async fn level(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Level>, DbErr> {
    let data_id = data_server_of(db, guild_id, level::Entity).await;
    let data_id = data_id.as_str();
    let of_member = || {
        search!(level::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
    };
    let reached = of_member()
        .columns([level::Column::Level, level::Column::Xp])
        .into_tuple::<(i32, i32)>()
        .one(db);
    let own_xp = of_member().column(level::Column::Xp).into_query();
    let ahead = search!(level::Entity => GuildId eq data_id)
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
    guild_id: &str,
    user_id: &str,
) -> Result<Option<Money>, DbErr> {
    let data_id = data_server_of(db, guild_id, wallet::Entity).await;
    let data_id = data_id.as_str();
    let own_balance = || {
        search!(wallet::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .column(wallet::Column::Balance)
    };
    let balance = own_balance().into_tuple::<i32>().one(db);
    let ahead = search!(wallet::Entity => GuildId eq data_id)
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
