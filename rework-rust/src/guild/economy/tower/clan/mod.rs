//! `GET /economy/tower/clan`: the tower the clans climb against each other
//! once a week, its settings, the climb under way and how the last one ended.
mod climb_settings;

use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::PICTURE;
use crate::enter;
use base_database::db::read_column;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_community_life::clan;
use entities_games::{
    rpg_clan_tower_config as tower, rpg_clan_tower_conquest as conquest,
    rpg_clan_tower_event as climb, rpg_tower_run as run,
};
use entities_servers::guild;
use guild_core::{access::InGuild, network::data_server};
use guild_members::member_file::member_profile::reading_zone;

pub(super) use climb_settings::Settings;

const CLIMBERS_SHOWN: usize = 3;

/// Where a clan stands: the highest floor it took, and by whom each was.
struct Standing {
    clan_id: String,
    floors: i32,
    reached_at: NaiveDateTime,
    /// The floors each member took, the most first.
    climbers: Vec<(String, i64)>,
}

/// The highest first, then the first to have got there.
fn ranked(conquests: Vec<conquest::Model>) -> Vec<Standing> {
    let mut standings: Vec<Standing> = Vec::new();
    for taken in conquests {
        let place = standings
            .iter()
            .position(|standing| standing.clan_id == taken.clan_id)
            .unwrap_or_else(|| {
                standings.push(Standing {
                    clan_id: taken.clan_id,
                    floors: taken.floor,
                    reached_at: taken.conquered_at,
                    climbers: Vec::new(),
                });
                standings.len() - 1
            });
        let standing = &mut standings[place];
        if taken.floor > standing.floors {
            standing.floors = taken.floor;
            standing.reached_at = taken.conquered_at;
        }
        match standing
            .climbers
            .iter_mut()
            .find(|(user_id, _)| *user_id == taken.user_id)
        {
            Some((_, floors)) => *floors += 1,
            None => standing.climbers.push((taken.user_id, 1)),
        }
    }
    for standing in &mut standings {
        standing.climbers.sort_by_key(|(_, floors)| -floors);
    }
    standings.sort_by(|a, b| {
        let by_floor = b.floors.cmp(&a.floors);
        by_floor.then(a.reached_at.cmp(&b.reached_at))
    });
    standings
}

/// The floors each clan climbed in all, those of the climbs under way
/// included: someone on the third floor climbed two.
async fn floors_climbed(db: &ADb, climb_id: &str) -> Result<HashMap<String, i64>, DbErr> {
    let climbed: Vec<(String, Option<i64>, i64)> = run::Entity::find()
        .select_only()
        .column(run::Column::ClanId)
        .column_as(run::Column::Floor.sum(), "floors")
        .column_as(run::Column::Id.count(), "runs")
        .filter(run::Column::ClanEventId.eq(climb_id))
        .filter(run::Column::ClanId.is_not_null())
        .group_by(run::Column::ClanId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(climbed
        .into_iter()
        .map(|(clan_id, floors, runs)| (clan_id, Ord::max(0, floors.unwrap_or(0) - runs)))
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanAnswer {
    pub settings: Value,
    pub clans_enabled: bool,
    pub current: Value,
    pub last: Option<ClanSeason>,
    pub next_opens_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanSeason {
    pub starts_at: String,
    pub ends_at: String,
    pub results: Option<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownClan<'a> {
    pub clan_id: &'a str,
    pub name: &'a str,
    pub floors: i32,
    pub rank: i32,
    pub climbers: Vec<ClanClimber<'a>>,
    pub total_floors: i64,
    pub milestones: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanClimber<'a> {
    pub user_id: &'a str,
    pub floors: i64,
    pub display_name: &'a str,
}

/// `GET /economy/tower/clan`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let climb_that_is = |status: &str| {
        climb::Entity::find()
            .filter(climb::Column::GuildId.eq(data_id.as_str()))
            .filter(climb::Column::Status.eq(status))
            .order_by_desc(climb::Column::StartsAt)
            .one(db)
    };
    let clans = clan::Entity::find()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name])
        .filter(clan::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, String)>()
        .all(db);
    // The settings and the clans being on are the server's own.
    let has_clans = read_column::<guild::Entity, bool>(
        db,
        guild::Column::ClansEnabled,
        (guild::Column::Id, guild_id),
    );
    let (settings, has_clans, open, last, clans, zone) = tokio::try_join!(
        tower::Entity::find_by_id(guild_id.to_string()).one(db),
        has_clans,
        climb_that_is("OPEN"),
        climb_that_is("CLOSED"),
        clans,
        reading_zone(db, guild_id, ""),
    )?;
    let settings = Settings::of(settings.as_ref());

    let current = match &open {
        None => Value::Null,
        Some(open) => {
            let conquests = conquest::Entity::find()
                .filter(conquest::Column::EventId.eq(open.id.as_str()))
                .all(db);
            let (conquests, climbed) = tokio::try_join!(conquests, floors_climbed(db, &open.id))?;
            let mut standings = ranked(conquests);
            for standing in &mut standings {
                standing.climbers.truncate(CLIMBERS_SHOWN);
            }
            let user_ids: HashSet<&str> = standings
                .iter()
                .flat_map(|standing| &standing.climbers)
                .map(|(user_id, _)| user_id.as_str())
                .collect();
            let user_ids: Vec<&str> = user_ids.into_iter().collect();
            let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
            let names: HashMap<String, String> = clans.into_iter().collect();
            let standings: Vec<_> = (1..)
                .zip(&standings)
                .map(|(rank, standing): (i32, &Standing)| {
                    let climbers: Vec<_> = standing
                        .climbers
                        .iter()
                        .map(|(user_id, floors)| {
                            let name = known.get(user_id).and_then(Known::name);
                            ClanClimber {
                                user_id,
                                floors: *floors,
                                display_name: name.unwrap_or(user_id),
                            }
                        })
                        .collect();
                    let total = climbed.get(&standing.clan_id).copied().unwrap_or(0);
                    let is_reached = |milestone: &&i32| total >= i64::from(**milestone);
                    let name = names.get(&standing.clan_id).map(String::as_str);
                    ShownClan {
                        clan_id: &standing.clan_id,
                        name: name.unwrap_or_default(),
                        floors: standing.floors,
                        rank,
                        climbers,
                        total_floors: total,
                        milestones: settings.milestones.iter().filter(is_reached).count(),
                    }
                })
                .collect();
            json!({
                "startsAt": iso_date(&open.starts_at),
                "endsAt": iso_date(&open.ends_at),
                "standings": standings,
            })
        }
    };
    let last = last.map(|last| ClanSeason {
        starts_at: iso_date(&last.starts_at),
        ends_at: iso_date(&last.ends_at),
        results: last.results,
    });
    let next = open.is_none().then(|| settings.next_opening(zone));
    Ok(Json(ClanAnswer {
        settings: settings.shown,
        clans_enabled: has_clans.unwrap_or(false),
        current,
        last,
        next_opens_at: next.as_ref().map(iso_date),
    })
    .into_response())
}
