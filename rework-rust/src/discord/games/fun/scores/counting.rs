//! What each member did at the counting.
// Bot: countingStatsService.ts.
use runique::{
    chrono::NaiveDateTime,
    prelude::*,
    sea_orm::sea_query::{ExprTrait, OnConflict},
    translation::Lang,
};

use discord_shared::language::said;
use entities_community_life::{
    fun_counting_player::{ActiveModel, Column, Entity, Model},
    fun_game_state as games,
};

/// A mistake costs as much as a hundred right numbers.
const PENALTY: i32 = 100;

pub async fn count_success(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    number: i32,
) -> Result<(), DbErr> {
    games::Entity::update_many()
        .col_expr(games::Column::CountingRecord, Expr::value(number))
        .filter(games::Column::GuildId.eq(guild_id))
        .filter(games::Column::CountingRecord.lt(number))
        .exec(db)
        .await?;
    count(db, guild_id, user_id, (1, 0)).await
}

pub async fn count_mistake(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    count(db, guild_id, user_id, (0, 1)).await
}

/// Adds these right numbers and these mistakes to those of the member.
async fn count(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    (correct, failed): (i32, i32),
) -> Result<(), DbErr> {
    let score = correct - PENALTY * failed;
    let player = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        correct: Set(correct),
        failed: Set(failed),
        score: Set(score),
    };
    let held = |column: Column| Expr::col((Entity, column));
    Entity::insert(player)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(Column::Correct, held(Column::Correct).add(correct))
                .value(Column::Failed, held(Column::Failed).add(failed))
                .value(Column::Score, held(Column::Score).add(score))
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// The `most` members with the best scores.
pub async fn best_of(db: &ADb, guild_id: &str, most: u64) -> Result<Vec<Model>, DbErr> {
    search!(Entity => GuildId eq guild_id, desc Score)
        .limit(most)
        .all(db)
        .await
}

/// How long ago, as Discord shows it to each member in their own language.
pub fn moment(date: Option<NaiveDateTime>, lang: Lang) -> String {
    date.map_or_else(
        || said(lang, "counting_never"),
        |date| format!("<t:{}:R>", date.and_utc().timestamp()),
    )
}
