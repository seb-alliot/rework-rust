//! Where the members stand in a season: by what they earned since it opened
//! while it runs, as it was written down once it ended.
use runique::{
    chrono::NaiveDateTime,
    prelude::*,
    sea_orm::{Condition, ConnectionTrait, FromQueryResult, JoinType, RelationDef},
};
use sea_query::{Func, Order};

use base_database::db::now;
use base_memory::wellbeing_team;
use entities_measures::member_daily_stat as day;
use entities_progression::{
    leveling_season as season, leveling_season::SeasonStatus, member_level as level,
    season_baseline as opening, season_snapshot as archived,
};
use entities_servers::guild;
use guild_core::network::data_server_of;

/// The first `most` members of a season of the server: as they stand now while it runs, as
/// they were written down once it ended. Nobody when it has no such season.
pub async fn leaderboard(
    db: &ADb,
    guild_id: &str,
    season_id: &str,
    most: u64,
) -> Result<Vec<SeasonLine>, DbErr> {
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let asked: Option<(SeasonStatus, NaiveDateTime)> =
        search!(season::Entity => Id eq season_id, GuildId eq data_id.as_str())
            .into_select()
            .select_only()
            .columns([season::Column::Status, season::Column::StartDate])
            .into_tuple()
            .one(db)
            .await?;
    match asked {
        None => Ok(Vec::new()),
        Some((SeasonStatus::Active, start)) => {
            let kept_out = kept_out(db, guild_id).await?;
            let end = now();
            let counted = Counted {
                season_id,
                start,
                end,
            };
            under_way(db, guild_id, &data_id, counted, &kept_out, most).await
        }
        Some(_) => at_the_end(db, guild_id, season_id, most).await,
    }
}

/// The rank of the member `user_id` and what they earned, however far they are; `None` when
/// they aren't ranked.
pub async fn standing_of(
    db: &ADb,
    guild_id: &str,
    season: &season::Model,
    user_id: &str,
) -> Result<Option<(i64, i32)>, DbErr> {
    use sea_query::ExprTrait;

    let season_id = season.id.as_str();
    if season.status != SeasonStatus::Active {
        let ranked = search!(archived::Entity => SeasonId eq season_id, UserId eq user_id)
            .first(db)
            .await?;
        return Ok(ranked.map(|ranked| (ranked.rank.into(), ranked.xp)));
    }
    let kept_out = kept_out(db, guild_id).await?;
    let mine: Option<i32> = taking_part(&season.guild_id, season_id, &kept_out)
        .expr_as(earned(), "earned")
        .filter(level::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some(mine) = mine else {
        return Ok(None);
    };
    // Ranked as `under_way` does.
    let as_much_and_first = Condition::all()
        .add(earned().eq(mine))
        .add(level::Column::UserId.lt(user_id));
    let ahead = Condition::any()
        .add(earned().gt(mine))
        .add(as_much_and_first);
    let ahead: Option<i64> = taking_part(&season.guild_id, season_id, &kept_out)
        .column_as(level::Column::Id.count(), "ahead")
        .filter(ahead)
        .into_tuple()
        .one(db)
        .await?;
    Ok(Some((ahead.unwrap_or(0) + 1, mine)))
}

/// Where a member stood at the end of a season.
#[derive(FromQueryResult)]
pub struct RankedSeason {
    pub number: i32,
    pub name: String,
    pub rank: i32,
    pub xp: i32,
}

/// The seasons over a member was ranked in, from the latest.
pub async fn history_of(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    most: u64,
) -> Result<Vec<RankedSeason>, DbErr> {
    search!(archived::Entity => GuildId eq guild_id, UserId eq user_id)
        .into_select()
        .select_only()
        .columns([archived::Column::Rank, archived::Column::Xp])
        .column(season::Column::Number)
        .column(season::Column::Name)
        .inner_join(season::Entity)
        .filter(season::Column::Status.eq(SeasonStatus::Ended))
        .order_by_desc(season::Column::Number)
        .limit(most)
        .into_model()
        .all(db)
        .await
}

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
async fn at_the_end(
    db: &ADb,
    guild_id: &str,
    season_id: &str,
    most: u64,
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
    .limit(most)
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
