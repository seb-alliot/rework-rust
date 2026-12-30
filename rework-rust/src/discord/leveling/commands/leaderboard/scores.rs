//! Who the ten first are.
//!
//! What the members do each day belongs to each server, even in a network; their XP may be
//! shared.
use std::cmp::Reverse;

use runique::{chrono::TimeDelta, prelude::*};
use sea_query::{ExprTrait, SimpleExpr};

use super::Kind;
use base_database::data_server::data_server_of;
use entities_measures::member_daily_stat as day;
use entities_progression::member_level as level;
use guild_progression::levels::Curve;

const SHOWN: u64 = 10;

pub struct Score {
    pub user_id: String,
    pub score: i64,
    pub level: i64,
}

pub(super) async fn ten_first(
    db: &ADb,
    guild_id: &str,
    kind: Kind,
    days: i64,
    curve: &Curve,
) -> Result<Vec<Score>, DbErr> {
    let levels_id = data_server_of(db, guild_id, level::Entity).await;
    if kind == Kind::Xp {
        by_xp(db, &levels_id, curve).await
    } else {
        by_activity(db, guild_id, &levels_id, kind, days, curve).await
    }
}

async fn by_xp(db: &ADb, levels_id: &str, curve: &Curve) -> Result<Vec<Score>, DbErr> {
    let lines = search!(level::Entity => GuildId eq levels_id, desc Xp)
        .limit(SHOWN)
        .all(db)
        .await?;
    let lines = lines.into_iter().map(|line| Score {
        score: i64::from(line.xp),
        level: curve.level_of(line.xp.into()),
        user_id: line.user_id,
    });
    let mut scores: Vec<Score> = lines.collect();
    scores.sort_by_key(|score| Reverse((score.level, score.score)));
    Ok(scores)
}

async fn by_activity(
    db: &ADb,
    guild_id: &str,
    levels_id: &str,
    kind: Kind,
    days: i64,
    curve: &Curve,
) -> Result<Vec<Score>, DbErr> {
    let (written, spoken) = (
        || day::Column::MessagesCount.sum(),
        || day::Column::VoiceMinutes.sum(),
    );
    let score = || -> SimpleExpr {
        match kind {
            Kind::Messages => written(),
            Kind::Voice => spoken(),
            Kind::Mixed | Kind::Xp => written().add(spoken()).add(spoken()),
        }
    };
    // The days are kept in UTC.
    let since = Utc::now().date_naive() - TimeDelta::days(days);
    let since = since.format("%Y-%m-%d").to_string();
    let first = search!(day::Entity => GuildId eq guild_id, DateKey gte since)
        .into_select()
        .select_only()
        .column(day::Column::UserId)
        .column_as(score(), "score")
        .group_by(day::Column::UserId)
        .order_by_desc(score())
        .limit(SHOWN)
        .into_tuple::<(String, Option<i64>)>()
        .all(db)
        .await?;

    let user_ids: Vec<&str> = first.iter().map(|(user_id, _)| user_id.as_str()).collect();
    let levels = search!(level::Entity => GuildId eq levels_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([level::Column::UserId, level::Column::Xp])
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?;
    let levels: HashMap<String, i64> = levels
        .into_iter()
        .map(|(user_id, xp)| (user_id, curve.level_of(xp.into())))
        .collect();
    let scores = first.into_iter().map(|(user_id, score)| Score {
        score: score.unwrap_or(0),
        level: levels.get(&user_id).copied().unwrap_or(0),
        user_id,
    });
    Ok(scores.collect())
}
