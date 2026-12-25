//! The levels, the rankings and the quests.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{CONTRIBUTIONS_AT_ONCE, FEWEST_MEMBERS};
use crate::{
    network::data_server,
    user::rank_card::level_curve::{Curve, USUAL},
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
    let settings = level_config::Entity::find()
        .filter(level_config::Column::GuildId.is_in(levels.iter().map(|(id, _)| id.as_str())))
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
    for (guild_id, xp) in xp_by_server(db, user_id, MOST_RANKINGS).await? {
        // The levels of a server in a network are kept on the one whose data it uses.
        let data_id = data_server(db, &guild_id).await;
        let ranking = || {
            member_level::Entity::find().filter(member_level::Column::GuildId.eq(data_id.as_str()))
        };
        let rivals = ranking()
            .filter(member_level::Column::UserId.ne(user_id))
            .filter(member_level::Column::Xp.gte(xp))
            .count(db)
            .await?;
        if rivals > 0 {
            continue;
        }
        let members = ranking()
            .filter(member_level::Column::Xp.gt(0))
            .count(db)
            .await?;
        if members >= FEWEST_MEMBERS {
            return Ok(1.0);
        }
    }
    Ok(0.0)
}

/// The quests the member saw through. One of their own counts each time it
/// paid; a team's counts for each member who gave to it, once the team is paid.
pub(super) async fn quests_done(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let own: Option<Option<i64>> = quest_progress::Entity::find()
        .select_only()
        .column_as(quest_progress::Column::Completions.sum(), "done")
        .filter(quest_progress::Column::UserId.eq(user_id))
        .filter(quest_progress::Column::TeamKey.eq(""))
        .into_tuple()
        .one(db)
        .await?;
    let mut done = own.flatten().unwrap_or(0);

    let mut after: Option<String> = None;
    loop {
        let mut given = quest_progress::Entity::find()
            .select_only()
            .columns([
                quest_progress::Column::Id,
                quest_progress::Column::QuestId,
                quest_progress::Column::TeamKey,
                quest_progress::Column::WindowKey,
            ])
            .filter(quest_progress::Column::UserId.eq(user_id))
            .filter(quest_progress::Column::TeamKey.ne(""))
            .filter(quest_progress::Column::Current.gt(0));
        if let Some(after) = &after {
            given = given.filter(quest_progress::Column::Id.gt(after.as_str()));
        }
        let given: Vec<(String, String, String, String)> = given
            .order_by_asc(quest_progress::Column::Id)
            .limit(CONTRIBUTIONS_AT_ONCE)
            .into_tuple()
            .all(db)
            .await?;
        let Some((last, ..)) = given.last() else {
            break;
        };
        after = Some(last.clone());
        let is_last_page = (given.len() as u64) < CONTRIBUTIONS_AT_ONCE;

        let mut of_teams = Condition::any();
        for (_, quest_id, team_key, window_key) in &given {
            of_teams = of_teams.add(
                Condition::all()
                    .add(team_progress::Column::QuestId.eq(quest_id.as_str()))
                    .add(team_progress::Column::TeamKey.eq(team_key.as_str()))
                    .add(team_progress::Column::WindowKey.eq(window_key.as_str())),
            );
        }
        let paid = team_progress::Entity::find()
            .filter(team_progress::Column::RewardedAt.is_not_null())
            .filter(of_teams)
            .count(db)
            .await?;
        done += paid as i64;
        if is_last_page {
            break;
        }
    }
    Ok(done)
}
