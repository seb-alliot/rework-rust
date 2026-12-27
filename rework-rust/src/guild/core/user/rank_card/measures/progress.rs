//! The levels, the rankings and the quests.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, JoinType};
use sea_query::ExprTrait;

use super::FEWEST_MEMBERS;
use crate::{
    network::data_servers,
    user::rank_card::level_curve::{Curve, CurveSettings, USUAL},
};
use entities_games::{
    rpg_quest_progress as quest_progress, rpg_quest_team_progress as team_progress,
};
use entities_progression::{level_config, member_level};

/// The servers looked at for a first place, those with the most XP first.
const MOST_RANKINGS: u64 = 25;

const MOST_LEVELS: u64 = 200;

/// The member's XP on each server where they have some, the most first.
async fn xp_by_server(db: &ADb, user_id: &str, most: u64) -> Result<Vec<(String, i32)>, DbErr> {
    member_level::Entity::find()
        .select_only()
        .columns([member_level::Column::GuildId, member_level::Column::Xp])
        .filter(member_level::Column::UserId.eq(user_id))
        .filter(member_level::Column::Xp.gt(0))
        .order_by_desc(member_level::Column::Xp)
        .limit(most)
        .into_tuple()
        .all(db)
        .await
}

/// The highest level the member reached, by the curve of each server. The
/// settings are only read: a server that never set the levels gets no line.
pub(super) async fn highest_level(db: &ADb, user_id: &str) -> Result<f64, DbErr> {
    let levels = xp_by_server(db, user_id, MOST_LEVELS).await?;
    if levels.is_empty() {
        return Ok(0.0);
    }
    let settings: Vec<CurveSettings> = level_config::Entity::find()
        .filter(level_config::Column::GuildId.is_in(levels.iter().map(|(id, _)| id.as_str())))
        .into_partial_model()
        .all(db)
        .await?;
    let curves: HashMap<&str, Curve> = settings
        .iter()
        .map(|settings| (settings.guild_id.as_str(), Curve::of(settings)))
        .collect();
    let highest = levels
        .iter()
        .map(|(guild_id, xp)| {
            let curve = curves.get(guild_id.as_str()).unwrap_or(&USUAL);
            curve.level_from(f64::from(*xp))
        })
        .fold(0.0, f64::max);
    Ok(highest)
}

/// 1 when the member is alone at the top of a server's ranking. A tie doesn't
/// make a first, and members without XP don't make a ranking.
pub(super) async fn first_places(db: &ADb, user_id: &str) -> Result<f64, DbErr> {
    let levels = xp_by_server(db, user_id, MOST_RANKINGS).await?;
    if levels.is_empty() {
        return Ok(0.0);
    }
    let ids: Vec<&str> = levels.iter().map(|(id, _)| id.as_str()).collect();
    let data_ids = data_servers(db, &ids).await;
    // Two servers may share a ranking: the member's best XP decides there.
    let mut best: HashMap<&str, i32> = HashMap::new();
    for (guild_id, xp) in &levels {
        let data_id = data_ids.get(guild_id).unwrap_or(guild_id);
        let known = best.entry(data_id).or_insert(*xp);
        *known = Ord::max(*known, *xp);
    }

    let ahead = best.iter().fold(Condition::any(), |ahead, (id, xp)| {
        ahead.add(
            Condition::all()
                .add(member_level::Column::GuildId.eq(*id))
                .add(member_level::Column::Xp.gte(*xp)),
        )
    });
    let with_rivals: Vec<String> = member_level::Entity::find()
        .select_only()
        .column(member_level::Column::GuildId)
        .distinct()
        .filter(member_level::Column::UserId.ne(user_id))
        .filter(ahead)
        .into_tuple()
        .all(db)
        .await?;
    best.retain(|id, _| !with_rivals.iter().any(|rival| rival == id));
    if best.is_empty() {
        return Ok(0.0);
    }

    let large_enough: Option<String> = member_level::Entity::find()
        .select_only()
        .column(member_level::Column::GuildId)
        .filter(member_level::Column::GuildId.is_in(best.into_keys()))
        .filter(member_level::Column::Xp.gt(0))
        .group_by(member_level::Column::GuildId)
        .having(ExprTrait::gte(
            member_level::Column::Id.count(),
            FEWEST_MEMBERS,
        ))
        .into_tuple()
        .one(db)
        .await?;
    Ok(if large_enough.is_some() { 1.0 } else { 0.0 })
}

/// The quests the member saw through. One of their own counts each time it
/// paid; a team's counts for each member who gave to it, once the team is paid.
pub(super) async fn quests_done(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let own = quest_progress::Entity::find()
        .select_only()
        .column_as(quest_progress::Column::Completions.sum(), "done")
        .filter(quest_progress::Column::UserId.eq(user_id))
        .filter(quest_progress::Column::TeamKey.eq(""))
        .into_tuple::<Option<i64>>()
        .one(db);
    let to_team: RelationDef = quest_progress::Entity::belongs_to(team_progress::Entity)
        .from((
            quest_progress::Column::QuestId,
            quest_progress::Column::TeamKey,
            quest_progress::Column::WindowKey,
        ))
        .to((
            team_progress::Column::QuestId,
            team_progress::Column::TeamKey,
            team_progress::Column::WindowKey,
        ))
        .into();
    let with_teams = quest_progress::Entity::find()
        .join(JoinType::InnerJoin, to_team)
        .filter(quest_progress::Column::UserId.eq(user_id))
        .filter(quest_progress::Column::TeamKey.ne(""))
        .filter(quest_progress::Column::Current.gt(0))
        .filter(team_progress::Column::RewardedAt.is_not_null())
        .count(db);
    let (own, with_teams) = tokio::try_join!(own, with_teams)?;
    Ok(own.flatten().unwrap_or(0) + with_teams as i64)
}
