//! `GET /economy/tower`: the Tower the players climb, its settings and drawn
//! floors, its rewards, its rankings, and what the climbs tell of it.
//!
//! In a network each server has its own settings and floors, but the climbs
//! and the rewards are shared.
mod answers;
pub mod clan;
pub mod clan_changes;
mod floors;
mod played;
mod rankings;
pub mod restarts;
pub mod reward_changes;
mod settings;
pub mod settings_changes;

use runique::axum::{body::Body, http};
use runique::prelude::*;
use std::borrow::Cow;

pub use answers::{
    DayClimb, ListedFoe, Ranked, SeasonClimbs, ShownTowerSettings, TowerAnswer, TowerDaily,
    TowerLimits, TowerLimitsMapSize, TowerStats,
};

use super::enter;
use crate::creatures::known_monsters::{Bestiary, Creature};
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members, usual_picture};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_tower_config as tower, rpg_tower_profile as climber, rpg_tower_reward as reward,
};
use guild_core::{access::InGuild, network::data_server};
use guild_members::member_file::member_profile::reading_zone;
use rankings::{daily_ranking, ranking, runs_by_status};

const MOST_REWARDS: u8 = 40;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

/// `climbed` with the name and the picture of its climber.
fn with_identity<'a, T>(
    climbed: T,
    user_id: &'a str,
    known: &'a HashMap<String, Known>,
) -> Ranked<'a, T> {
    let who = known.get(user_id);
    let picture = |who: &'a Known| match who.picture() {
        Some(own) => Cow::Borrowed(own),
        None => Cow::Owned(usual_picture(user_id)),
    };
    Ranked {
        climbed,
        user_id,
        display_name: who.and_then(Known::name).unwrap_or(user_id),
        avatar_url: who.map(picture),
    }
}

/// The drawn floors of a tower: those written since floors exist, else the
/// only map of an older tower.
fn floors_of(tower: &tower::Model) -> Vec<floors::Floor> {
    let stored = tower.layouts.as_array().map(Vec::as_slice);
    if let Some(stored) = stored.filter(|floors| !floors.is_empty()) {
        return floors::read(stored);
    }
    let older = tower.layout.as_ref().filter(|map| !map.is_null());
    older.map_or_else(Vec::new, |map| floors::read(std::slice::from_ref(map)))
}

/// The settings of the tower and its floors, as the page reads them.
fn settings_shown<'a>(
    tower: Option<&'a tower::Model>,
    drawn: &'a [floors::Floor],
) -> ShownTowerSettings<'a> {
    let season = tower.map(|tower| tower.season_started_at);
    ShownTowerSettings {
        rules: settings::of_tower(tower),
        season_started_at: iso_date(&season.unwrap_or_default()),
        floors: drawn,
        fountain_gold: tower.map_or(0, |tower| tower.fountain_gold),
    }
}

const LIMITS: TowerLimits = TowerLimits {
    rewards_max: MOST_REWARDS,
    map_size: TowerLimitsMapSize {
        min: *floors::SIDE.start(),
        max: *floors::SIDE.end(),
    },
    map_rooms_max: floors::MOST_ROOMS,
    floors_max: floors::MOST_FLOORS,
};

/// A climb of the day, with who made it.
fn of_the_day<'a>(
    climb: &'a rankings::Climb,
    known: &'a HashMap<String, Known>,
) -> Ranked<'a, DayClimb<'a>> {
    let (user_id, floors, rooms, status, ended_at) = climb;
    let climbed = DayClimb {
        floors_cleared: *floors,
        rooms_explored: *rooms,
        status,
        ended_at: ended_at.as_ref().map(iso_date),
    };
    with_identity(climbed, user_id, known)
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

    let (bestiary, zone, tower) = tokio::try_join!(
        Bestiary::<Creature>::of_server(db, data_id),
        reading_zone(db, guild_id, ""),
        tower::Entity::find_by_id(guild_id.to_string()).one(db),
    )?;
    if bestiary.shipped().next().is_none() {
        // The bot writes the monsters of its game the first time.
        return Ok(forward_to_bot(request).await);
    }
    let day = Utc::now().with_timezone(&zone).date_naive().to_string();

    let rewards = reward::Entity::find()
        .filter(reward::Column::GuildId.eq(data_id))
        .order_by_asc(reward::Column::Kind)
        .order_by_asc(reward::Column::Floor)
        .order_by_asc(reward::Column::Price)
        .all(db);
    let players = climber::Entity::find()
        .filter(climber::Column::GuildId.eq(data_id))
        .count(db);
    let runs = runs_by_status(db, data_id);
    let ranked = ranking(db, data_id);
    let daily = daily_ranking(db, data_id, &day);
    let drawn = tower.as_ref().map(floors_of).unwrap_or_default();
    let places = floors::places(&drawn);
    let prints: Vec<String> = drawn.iter().map(floors::Floor::print).collect();
    let (rewards, players, runs, ranked, daily, death_map, insights) = tokio::try_join!(
        rewards,
        players,
        runs,
        ranked,
        daily,
        played::deaths_by_room(db, data_id, &prints),
        played::insights(db, data_id, &drawn, &places, &prints),
    )?;
    let user_ids: HashSet<&str> = ranked
        .iter()
        .map(|(user_id, ..)| user_id.as_str())
        .chain(daily.iter().map(|(user_id, ..)| user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;

    let foes = bestiary.shown().map(|monster| ListedFoe {
        name: &monster.name,
        emoji: &monster.emoji,
        is_boss: monster.is_boss,
        enabled: monster.enabled,
    });
    let best_floor = ranked.first().map_or(0, |(_, floor, ..)| *floor);
    let leaderboard = ranked
        .iter()
        .map(|(user_id, floor, rooms, reached_at, runs)| {
            let climbed = SeasonClimbs {
                best_floor: *floor,
                best_rooms: *rooms,
                best_floor_at: reached_at.as_ref().map(iso_date),
                total_runs: *runs,
            };
            with_identity(climbed, user_id, &known)
        });
    let daily = daily.iter().map(|climb| of_the_day(climb, &known));
    let all_runs: i64 = runs.iter().map(|(_, runs)| runs).sum();
    let active = runs.iter().find(|(status, _)| status == "ACTIVE");
    Ok(Json(TowerAnswer {
        settings: settings_shown(tower.as_ref(), &drawn),
        death_map,
        rewards: rewards.iter().map(whole_row).collect(),
        foes: foes.collect(),
        stats: TowerStats {
            players,
            runs: all_runs,
            active_runs: active.map_or(0, |(_, runs)| *runs),
            best_floor,
        },
        insights,
        leaderboard: leaderboard.collect(),
        daily: TowerDaily {
            day_key: day,
            leaderboard: daily.collect(),
        },
        limits: LIMITS,
    })
    .into_response())
}
