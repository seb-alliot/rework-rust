//! Where the members stand: their points, their rank, what they may still give today.
use runique::chrono::NaiveDateTime;
use runique::prelude::*;
use sea_query::Func;

use super::{kept_settings::KeptSettings, member_summary::rank_of, start_of};
use base_database::{data_server::data_server, db::read_column};
use base_scheduling::time_zones::zone_of;
use entities_progression::reputation_vote::{Column, Entity, ReputationVoteKind};
use entities_servers::guild;

pub struct Standing {
    pub points: i64,
    /// A tie shares its rank.
    pub rank: u64,
    /// The thanks the member may still give today.
    pub votes_left: i64,
    pub daily_limit: i32,
}

pub async fn of_member(engine: &AEngine, guild_id: &str, user_id: &str) -> Result<Standing, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let votes = async {
        let day = today(db, guild_id).await?;
        votes_on(db, &data_id, user_id, &day).await
    };
    let (points, rank, votes, settings) = tokio::try_join!(
        points_of(db, &data_id, user_id),
        rank_of(db, &data_id, user_id),
        votes,
        KeptSettings::read(engine, guild_id),
    )?;
    Ok(Standing {
        points,
        rank,
        votes_left: Ord::max(0, i64::from(settings.daily_limit) - votes),
        daily_limit: settings.daily_limit,
    })
}

pub struct Leaderboard {
    /// Each with their points, the first ahead.
    pub leaders: Vec<(String, i64)>,
    /// How many members gave thanks over the period.
    pub givers: i64,
}

/// The `most` first members over the `period`: `week`, `month`, or anything else since
/// ever. Points taken by the staff may leave some of them at zero or below.
pub async fn leaderboard(
    db: &ADb,
    guild_id: &str,
    period: Option<&str>,
    most: u64,
) -> Result<Leaderboard, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let since = start_of(period);
    let (leaders, givers) = tokio::try_join!(
        leaders(db, &data_id, since, most),
        givers(db, &data_id, since),
    )?;
    let leaders = leaders.into_iter();
    Ok(Leaderboard {
        leaders: leaders
            .map(|(user_id, points)| (user_id, points.unwrap_or_default()))
            .collect(),
        givers,
    })
}

/// The members with the most points over the period.
pub(super) async fn leaders(
    db: &ADb,
    data_id: &str,
    since: Option<NaiveDateTime>,
    most: u64,
) -> Result<Vec<(String, Option<i64>)>, DbErr> {
    let mut received = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::ReceiverId)
        .column_as(Column::Value.sum(), "received");
    if let Some(since) = since {
        received = received.filter(Column::CreatedAt.gte(since));
    }
    received
        .group_by(Column::ReceiverId)
        .order_by_desc(Column::Value.sum())
        .limit(most)
        .into_tuple()
        .all(db)
        .await
}

async fn givers(db: &ADb, data_id: &str, since: Option<NaiveDateTime>) -> Result<i64, DbErr> {
    let mut thanks = search!(Entity => GuildId eq data_id, Kind eq ReputationVoteKind::Vote)
        .into_select()
        .select_only()
        .expr_as(Func::count_distinct(Expr::col(Column::GiverId)), "givers");
    if let Some(since) = since {
        thanks = thanks.filter(Column::CreatedAt.gte(since));
    }
    let givers: Option<i64> = thanks.into_tuple().one(db).await?;
    Ok(givers.unwrap_or_default())
}

/// What the member received, with what the staff gave and took.
pub(super) async fn points_of<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
) -> Result<i64, DbErr> {
    let points: Option<Option<i64>> = search!(Entity => GuildId eq data_id, ReceiverId eq user_id)
        .into_select()
        .select_only()
        .column_as(Column::Value.sum(), "points")
        .into_tuple()
        .one(db)
        .await?;
    Ok(points.flatten().unwrap_or_default())
}

/// How many thanks the member gave on the `day`.
pub(super) async fn votes_on<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    giver_id: &str,
    day: &str,
) -> Result<i64, DbErr> {
    let votes = search!(Entity => GuildId eq data_id, GiverId eq giver_id, Day eq day)
        .into_select()
        .count(db)
        .await?;
    Ok(i64::try_from(votes).unwrap_or(i64::MAX))
}

/// The day it is on the server, as the votes write it: `2026-12-30`.
pub(super) async fn today(db: &ADb, guild_id: &str) -> Result<String, DbErr> {
    let of_server = (guild::Column::Id, guild_id);
    let zone = read_column::<guild::Entity, String>(db, guild::Column::Timezone, of_server).await?;
    let now = Utc::now().with_timezone(&zone_of(zone.as_deref()));
    Ok(now.format("%Y-%m-%d").to_string())
}
