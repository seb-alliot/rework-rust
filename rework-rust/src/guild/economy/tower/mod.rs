//! `GET /economy/tower`: the Tower the players climb, its settings and drawn
//! floors, its rewards, its rankings, and what the climbs tell of it.
//!
//! In a network each server has its own settings and floors, but the climbs
//! and the rewards are shared.
pub mod clan;
pub mod clan_changes;
mod floors;
mod played;
pub mod restarts;
pub mod reward_changes;
mod settings;
pub mod settings_changes;

use crate::tower::played::ShownInsights;
use runique::axum::{body::Body, http};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use crate::creatures::bestiary::Bestiary;
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members, usual_picture};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_tower_config as tower, rpg_tower_profile as climber, rpg_tower_reward as reward,
    rpg_tower_run as run,
};
use guild_core::{access::InGuild, network::data_server};
use guild_members::member_file::member_profile::reading_zone;

const MOST_REWARDS: u8 = 40;
const RANKED: u64 = 10;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

/// The ten who climbed the highest this season.
async fn ranking(db: &ADb, data_id: &str) -> Result<Vec<climber::Model>, DbErr> {
    climber::Entity::find()
        .filter(climber::Column::GuildId.eq(data_id))
        .filter(climber::Column::BestFloor.gt(0))
        .order_by_desc(climber::Column::BestFloor)
        .order_by_desc(climber::Column::BestRooms)
        .order_by_asc(climber::Column::BestFloorAt)
        .limit(RANKED)
        .all(db)
        .await
}

/// The climbs of the day, which are the same for everybody: one by player.
type Climb = (String, i32, i32, String, Option<NaiveDateTime>);

async fn daily_ranking(db: &ADb, data_id: &str, day: &str) -> Result<Vec<Climb>, DbErr> {
    run::Entity::find()
        .select_only()
        .columns([
            run::Column::UserId,
            run::Column::FloorsCleared,
            run::Column::RoomsExplored,
            run::Column::Status,
            run::Column::EndedAt,
        ])
        .filter(run::Column::GuildId.eq(data_id))
        .filter(run::Column::Mode.eq("DAILY"))
        .filter(run::Column::DailyKey.eq(day))
        .filter(run::Column::Status.ne("ACTIVE"))
        .order_by_desc(run::Column::FloorsCleared)
        .order_by_desc(run::Column::RoomsExplored)
        .order_by_asc(run::Column::EndedAt)
        .limit(RANKED)
        .into_tuple()
        .all(db)
        .await
}

/// `line` with the name and the picture of its climber.
fn with_identity(mut line: Value, user_id: &str, known: &HashMap<String, Known>) -> Value {
    let who = known.get(user_id);
    let picture = who.map(|who| {
        let own = who.picture().map(str::to_string);
        own.unwrap_or_else(|| usual_picture(user_id))
    });
    line["userId"] = json!(user_id);
    line["displayName"] = json!(who.and_then(Known::name).unwrap_or(user_id));
    line["avatarUrl"] = json!(picture);
    line
}

/// The drawn floors of a tower: those written since floors exist, else the
/// only map of an older tower.
fn floors_of(tower: &tower::Model) -> Vec<floors::Floor> {
    let has_floors = |stored: &Value| stored.as_array().is_some_and(|floors| !floors.is_empty());
    if has_floors(&tower.layouts) {
        return floors::read(&tower.layouts);
    }
    let older = tower.layout.as_ref().filter(|map| !map.is_null());
    older.map_or_else(Vec::new, |map| floors::read(&json!([map])))
}

/// The settings of the tower and its floors, as the page reads them.
fn settings_shown(tower: Option<&tower::Model>, drawn: &[floors::Floor]) -> Value {
    let mut settings = settings::of_tower(tower);
    let season = tower.map(|tower| tower.season_started_at);
    settings["seasonStartedAt"] = json!(iso_date(&season.unwrap_or_default()));
    settings["floors"] = json!(floors::floors_as_json(drawn));
    settings["fountainGold"] = json!(tower.map_or(0, |tower| tower.fountain_gold));
    settings
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerAnswer<'a> {
    pub settings: Value,
    pub death_map: Value,
    pub rewards: Vec<Value>,
    pub foes: Vec<ListedFoe<'a>>,
    pub stats: TowerStats,
    pub insights: ShownInsights,
    pub leaderboard: Vec<Value>,
    pub daily: TowerDaily,
    pub limits: TowerLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerLimits {
    pub rewards_max: u8,
    pub map_size: TowerLimitsMapSize,
    pub map_rooms_max: usize,
    pub floors_max: u16,
}

#[derive(Serialize)]
pub struct TowerLimitsMapSize {
    pub min: i32,
    pub max: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerDaily {
    pub day_key: String,
    pub leaderboard: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerStats {
    pub players: u64,
    pub runs: i64,
    pub active_runs: i64,
    pub best_floor: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedFoe<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
    pub is_boss: bool,
    pub enabled: bool,
}

/// `GET /economy/tower`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();

    let bestiary = Bestiary::of_server(db, data_id).await?;
    if bestiary.shipped().next().is_none() {
        // The bot writes the monsters of its game the first time.
        return Ok(forward_to_bot(request).await);
    }
    let zone = reading_zone(db, guild_id, "").await?;
    let day = Utc::now().with_timezone(&zone).date_naive().to_string();

    let tower = tower::Entity::find_by_id(guild_id.to_string()).one(db);
    let rewards = reward::Entity::find()
        .filter(reward::Column::GuildId.eq(data_id))
        .order_by_asc(reward::Column::Kind)
        .order_by_asc(reward::Column::Floor)
        .order_by_asc(reward::Column::Price)
        .all(db);
    let players = climber::Entity::find()
        .filter(climber::Column::GuildId.eq(data_id))
        .count(db);
    let runs = run::Entity::find()
        .select_only()
        .column(run::Column::Status)
        .column_as(run::Column::Id.count(), "runs")
        .filter(run::Column::GuildId.eq(data_id))
        .group_by(run::Column::Status)
        .into_tuple::<(String, i64)>()
        .all(db);
    let ranked = ranking(db, data_id);
    let daily = daily_ranking(db, data_id, &day);
    let (tower, rewards, players, runs, ranked, daily) =
        tokio::try_join!(tower, rewards, players, runs, ranked, daily)?;

    let drawn = tower.as_ref().map(floors_of).unwrap_or_default();
    let places = floors::places(&drawn);
    let prints: Vec<String> = drawn.iter().map(floors::Floor::print).collect();
    let (death_map, insights) = tokio::try_join!(
        played::deaths_by_room(db, data_id, &prints),
        played::insights(db, data_id, &drawn, &places, &prints),
    )?;
    let user_ids: HashSet<&str> = ranked
        .iter()
        .map(|climber| climber.user_id.as_str())
        .chain(daily.iter().map(|(user_id, ..)| user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;

    let settings = settings_shown(tower.as_ref(), &drawn);

    let foes: Vec<_> = bestiary
        .shown()
        .map(|monster| ListedFoe {
            name: &monster.name,
            emoji: &monster.emoji,
            is_boss: monster.is_boss,
            enabled: monster.enabled,
        })
        .collect();
    let best_floor = ranked.first().map_or(0, |climber| climber.best_floor);
    let ranked: Vec<Value> = ranked
        .iter()
        .map(|climber| {
            let line = json!({
                "bestFloor": climber.best_floor,
                "bestRooms": climber.best_rooms,
                "bestFloorAt": climber.best_floor_at.as_ref().map(iso_date),
                "totalRuns": climber.total_runs,
            });
            with_identity(line, &climber.user_id, &known)
        })
        .collect();
    let daily: Vec<Value> = daily
        .iter()
        .map(|(user_id, floors, rooms, status, ended_at)| {
            let line = json!({
                "floorsCleared": floors,
                "roomsExplored": rooms,
                "status": status,
                "endedAt": ended_at.as_ref().map(iso_date),
            });
            with_identity(line, user_id, &known)
        })
        .collect();
    let all_runs: i64 = runs.iter().map(|(_, runs)| runs).sum();
    let active = runs.iter().find(|(status, _)| status == "ACTIVE");
    Ok(Json(TowerAnswer {
        settings,
        death_map,
        rewards: rewards.iter().map(whole_row).collect::<Vec<_>>(),
        foes,
        stats: TowerStats {
            players,
            runs: all_runs,
            active_runs: active.map_or(0, |(_, runs)| *runs),
            best_floor,
        },
        insights,
        leaderboard: ranked,
        daily: TowerDaily {
            day_key: day,
            leaderboard: daily,
        },
        limits: TowerLimits {
            rewards_max: MOST_REWARDS,
            map_size: TowerLimitsMapSize {
                min: *(floors::SIDE.start()),
                max: *(floors::SIDE.end()),
            },
            map_rooms_max: floors::MOST_ROOMS,
            floors_max: floors::MOST_FLOORS,
        },
    })
    .into_response())
}
