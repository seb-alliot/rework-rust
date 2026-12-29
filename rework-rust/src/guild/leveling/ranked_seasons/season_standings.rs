//! Where the members stand in a season: by what they earned since it opened
//! while it runs, as it was written down once it ended.
use runique::chrono::NaiveDateTime;
use runique::sea_orm::{Condition, ConnectionTrait, JoinType, RelationDef};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Func, Order};

use base_cache::wellbeing_team;
use entities_measures::member_daily_stat as day;
use entities_progression::{
    member_level as level, season_baseline as opening, season_snapshot as archived,
};
use entities_servers::guild;

/// The members shown of a season.
pub(crate) const SHOWN: u64 = 20;

/// The members a server keeps out of what is earned: those it names, and those
/// of the roles it names. Discord out of reach only costs the roles.
pub(crate) async fn kept_out(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    type Named = (Option<Vec<String>>, Option<Vec<String>>);
    let named: Option<Named> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ProgressionBlacklistUserIds,
            guild::Column::ProgressionBlacklistRoleIds,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let (users, roles) = named.unwrap_or_default();
    let mut users = users.unwrap_or_default();
    let roles = roles.unwrap_or_default();
    if !roles.is_empty() {
        match wellbeing_team::role_holders(guild_id, &roles).await {
            Ok(holders) => {
                for (user_id, _) in holders.iter() {
                    if !users.contains(user_id) {
                        users.push(user_id.clone());
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres exclus des saisons par leur rôle illisibles");
            }
        }
    }
    Ok(users)
}

/// What a member earned since the season opened: someone who came later started
/// from nothing.
fn earned() -> Expr {
    use sea_query::ExprTrait;

    let at_opening = Expr::col((opening::Entity, opening::Column::Xp));
    Expr::col((level::Entity, level::Column::Xp)).sub(Func::coalesce([at_opening, Expr::val(0)]))
}

/// The members who earned something in the season, whose levels are those of
/// `data_id`.
fn taking_part(data_id: &str, season_id: &str, kept_out: &[String]) -> Select<level::Entity> {
    use sea_query::ExprTrait;

    let season_id = season_id.to_string();
    let to_opening: RelationDef = level::Entity::belongs_to(opening::Entity)
        .from(level::Column::UserId)
        .to(opening::Column::UserId)
        .on_condition(move |_, opening| {
            let season = Expr::col((opening, opening::Column::SeasonId));
            Condition::all().add(season.eq(season_id.as_str()))
        })
        .into();
    let members = level::Entity::find()
        .select_only()
        .join(JoinType::LeftJoin, to_opening)
        .filter(level::Column::GuildId.eq(data_id))
        .filter(earned().gt(0));
    if kept_out.is_empty() {
        members
    } else {
        members.filter(level::Column::UserId.is_not_in(kept_out.iter().map(String::as_str)))
    }
}

/// A member in the leaderboard of a season.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonLine {
    pub user_id: String,
    pub rank: i64,
    pub xp: i32,
    pub level: i32,
    pub messages_count: i64,
    pub voice_minutes: i64,
}

/// A season under way, counted until `end`.
pub(crate) struct Counted<'a> {
    pub season_id: &'a str,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

/// The first `most` members of the season under way, with what they did in it.
pub(crate) async fn under_way<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    data_id: &str,
    counted: Counted<'_>,
    kept_out: &[String],
    most: u64,
) -> Result<Vec<SeasonLine>, DbErr> {
    let first: Vec<(String, i32, i32)> = taking_part(data_id, counted.season_id, kept_out)
        .column(level::Column::UserId)
        .column(level::Column::Level)
        .expr_as(earned(), "earned")
        .order_by(earned(), Order::Desc)
        .order_by_asc(level::Column::UserId)
        .limit(most)
        .into_tuple()
        .all(db)
        .await?;
    if first.is_empty() {
        return Ok(Vec::new());
    }

    // The figures of each day belong to the server itself.
    let done: Vec<(String, Option<i64>, Option<i64>)> = day::Entity::find()
        .select_only()
        .column(day::Column::UserId)
        .column_as(day::Column::MessagesCount.sum(), "messages")
        .column_as(day::Column::VoiceMinutes.sum(), "voice")
        .filter(day::Column::GuildId.eq(guild_id))
        .filter(day::Column::UserId.is_in(first.iter().map(|(user_id, ..)| user_id.as_str())))
        .filter(day::Column::DateKey.gte(day_of(&counted.start)))
        .filter(day::Column::DateKey.lte(day_of(&counted.end)))
        .group_by(day::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    let done: HashMap<String, (i64, i64)> = done
        .into_iter()
        .map(|(user_id, messages, voice)| (user_id, (messages.unwrap_or(0), voice.unwrap_or(0))))
        .collect();
    Ok(first
        .into_iter()
        .zip(1_i64..)
        .map(|((user_id, level, earned), rank)| {
            let (messages, voice) = done.get(&user_id).copied().unwrap_or_default();
            SeasonLine {
                user_id,
                rank,
                xp: earned,
                level,
                messages_count: messages,
                voice_minutes: voice,
            }
        })
        .collect())
}

/// The day in UTC, as the figures of the members name it.
fn day_of(date: &NaiveDateTime) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// The members who earned at least `least` in the season under way and what they
/// earned, the first ones first.
pub(crate) async fn above<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    season_id: &str,
    least: i64,
    kept_out: &[String],
) -> Result<Vec<(String, i32)>, DbErr> {
    use sea_query::ExprTrait;

    taking_part(data_id, season_id, kept_out)
        .column(level::Column::UserId)
        .expr_as(earned(), "earned")
        .filter(earned().gte(least))
        .order_by(earned(), Order::Desc)
        .order_by_asc(level::Column::UserId)
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTotal {
    pub participants: i64,
    pub total_xp: i64,
}

/// How many take part in the season under way, and what they earned together.
pub(crate) async fn totals<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    season_id: &str,
    kept_out: &[String],
) -> Result<ShownTotal, DbErr> {
    let totals: Option<(i64, Option<i64>)> = taking_part(data_id, season_id, kept_out)
        .column_as(level::Column::Id.count(), "members")
        .expr_as(Func::sum(earned()), "earned")
        .into_tuple()
        .one(db)
        .await?;
    let (members, earned) = totals.unwrap_or_default();
    Ok(ShownTotal {
        participants: members,
        total_xp: earned.unwrap_or(0),
    })
}

/// The first members of a season that ended. What was written down belongs to
/// the server itself.
pub(crate) async fn at_the_end(
    db: &ADb,
    guild_id: &str,
    season_id: &str,
) -> Result<Vec<SeasonLine>, DbErr> {
    let rows: Vec<(String, i32, i32, i32, i32, i32)> = search!(archived::Entity =>
        GuildId eq guild_id, SeasonId eq season_id, asc Rank)
    .into_select()
    .select_only()
    .columns([
        archived::Column::UserId,
        archived::Column::Rank,
        archived::Column::Xp,
        archived::Column::Level,
        archived::Column::MessagesCount,
        archived::Column::VoiceMinutes,
    ])
    .limit(SHOWN)
    .into_tuple()
    .all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(user_id, rank, xp, level, messages, voice)| SeasonLine {
            user_id,
            rank: rank.into(),
            xp,
            level,
            messages_count: messages.into(),
            voice_minutes: voice.into(),
        })
        .collect())
}
