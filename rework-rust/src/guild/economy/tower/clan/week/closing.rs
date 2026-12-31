//! The end of a week: the clans ranked, their points paid, the results kept
//! (`closeClanTowerEvent`).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{super::standings, CLOSED, OPEN, Settings};
use crate::tower::climbs::clan_settings_of;
use base_database::{data_server::data_server, db::now, server_part::ServerPart};
use entities_games::rpg_clan_tower_event::{Column, Entity, Model as Week};
use guild_progression::clans::{
    ServerClans, WHOLE_CLAN,
    contributions::{Points, credit_unshown, source::RPG_TOWER_CLAN},
    main_accounts, of_server,
};

/// What the week brings to a clan, as the dashboard reads it too.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Award {
    pub clan_id: String,
    pub name: String,
    pub rank: usize,
    pub floors: i32,
    /// The members who conquered floors, the most first.
    pub climbers: Vec<Climber>,
    /// The bonus of the podium, for the clan as a whole.
    pub podium: i64,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Climber {
    pub user_id: String,
    pub floors: i64,
    pub points: i64,
}

/// A week that has just been closed: the name of its tower, and what each clan won.
pub struct Closed {
    pub name: String,
    pub awards: Vec<Award>,
}

/// The weeks whose hour is past on the servers `is_ours`, those that turned the tower off
/// meanwhile included.
pub async fn over(db: &ADb, is_ours: fn(&str) -> bool) -> Result<Vec<Week>, DbErr> {
    let mut over = search!(Entity => Status eq OPEN, EndsAt lte now())
        .all(db)
        .await?;
    over.retain(|week| is_ours(&week.guild_id));
    Ok(over)
}

/// Closes the week and pays its clans; `None` when it was already closed. The climbs still
/// under way end by themselves, and conquer nothing more.
pub async fn close(db: &ADb, week: &Week) -> Result<Option<Closed>, DbErr> {
    let guild_id = week.guild_id.as_str();
    // Bot: all of this was read once the week was closed. A failure left it closed, and its
    // clans never paid.
    let row = clan_settings_of(db, guild_id).await?;
    let settings = Settings::of(row.as_ref());
    let server = ServerClans::of_server(db, guild_id).await?;
    let data_id = data_server(db, guild_id).await;
    let awards = awards_of(db, week, &data_id, &settings).await?;
    // Bot: the points went to the account that climbed. With two accounts, a member had two
    // lines in the ranking, and the second one repaid no debt.
    let climbers = awards.iter().flat_map(|award| &award.climbers);
    let user_ids: Vec<&str> = climbers.map(|climber| climber.user_id.as_str()).collect();
    let accounts = main_accounts(db, &data_id, &user_ids).await?;

    let taken = Entity::update_many()
        .col_expr(Column::Status, Expr::value(CLOSED))
        .col_expr(Column::ClosedAt, Expr::value(now()))
        .filter(Column::Id.eq(week.id.as_str()))
        .filter(Column::Status.eq(OPEN))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(None);
    }
    if let Some(server) = server.filter(|server| server.clans_enabled) {
        for award in &awards {
            pay(db, guild_id, server.current_clan_season, award, &accounts).await;
        }
    }
    let results: Value = json!({ "awards": awards });
    Entity::update_many()
        .col_expr(Column::Results, Expr::value(results))
        .filter(Column::Id.eq(week.id.as_str()))
        .exec(db)
        .await?;
    tracing::info!(guild_id, clans = awards.len(), "Tour de clan close");
    Ok(Some(Closed {
        name: settings.name.to_string(),
        awards,
    }))
}

/// A clan removed during the week receives nothing, and keeps its rank.
async fn awards_of(
    db: &ADb,
    week: &Week,
    data_id: &str,
    settings: &Settings<'_>,
) -> Result<Vec<Award>, DbErr> {
    let clans = of_server(db, data_id).await?;
    let mut names: HashMap<String, String> =
        clans.into_iter().map(|clan| (clan.id, clan.name)).collect();
    let standings = standings(db, &week.id).await?;
    let awards = (1..).zip(standings).filter_map(|(rank, standing)| {
        let name = names.remove(&standing.clan_id)?;
        let climbers = standing.climbers.into_iter();
        let climbers: Vec<Climber> = climbers
            .map(|(user_id, floors)| Climber {
                user_id,
                floors,
                points: floors * i64::from(settings.points_per_floor),
            })
            .collect();
        let podium = settings.podium_points.get(rank - 1);
        let podium = podium.copied().map_or(0, i64::from);
        let climbed: i64 = climbers.iter().map(|climber| climber.points).sum();
        Some(Award {
            clan_id: standing.clan_id,
            name,
            rank,
            floors: standing.floors,
            climbers,
            podium,
            total: podium + climbed,
        })
    });
    Ok(awards.collect())
}

/// Each climber for their floors, in the clan they took them for, then the podium to the
/// whole clan. One that fails doesn't hold back the others. The channel of the points gets
/// the results in one message, and none of these lines.
async fn pay(
    db: &ADb,
    guild_id: &str,
    season: i32,
    award: &Award,
    accounts: &HashMap<String, String>,
) {
    let climbers = award.climbers.iter().map(|climber| {
        let account = accounts.get(&climber.user_id).unwrap_or(&climber.user_id);
        (account.as_str(), climber.points)
    });
    let gains: Vec<(&str, i64)> = climbers.chain([(WHOLE_CLAN, award.podium)]).collect();
    for (user_id, amount) in gains.into_iter().filter(|(_, amount)| *amount > 0) {
        let points = Points::new(&award.clan_id, user_id, season, amount);
        let paid = credit_unshown(db, guild_id, points, RPG_TOWER_CLAN, |credited| {
            credited.granted
        });
        if let Err(error) = paid.await {
            let clan_id = &award.clan_id;
            tracing::error!(%error, guild_id, clan_id, user_id, "points de la Tour de clan non versés");
        }
    }
}
