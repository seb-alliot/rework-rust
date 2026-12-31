//! `GET /economy/tower/clan`: the tower the clans climb against each other
//! once a week, its settings, the climb under way and how the last one ended.
mod climb_settings;
pub mod week;

use runique::prelude::Serialize;
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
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
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};
use guild_members::member_file::member_profile::reading_zone;

pub use climb_settings::Settings;

const CLIMBERS_SHOWN: usize = 3;

/// Where a clan stands: the highest floor it took, and by whom each was.
pub struct Standing {
    pub clan_id: String,
    pub floors: i32,
    pub reached_at: NaiveDateTime,
    /// The floors each member took, the most first.
    pub climbers: Vec<(String, i64)>,
}

/// A floor taken for a clan.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "conquest::Entity")]
struct Taken {
    clan_id: String,
    user_id: String,
    floor: i32,
    conquered_at: NaiveDateTime,
}

/// The highest first, then the first to have got there.
fn ranked(conquests: Vec<Taken>) -> Vec<Standing> {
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

/// Where each clan stands in the climb of a week, the first one ahead.
pub async fn standings(db: &ADb, climb_id: &str) -> Result<Vec<Standing>, DbErr> {
    let conquests = search!(conquest::Entity => EventId eq climb_id)
        .into_select()
        .into_partial_model()
        .all(db)
        .await?;
    Ok(ranked(conquests))
}

/// The climb under way: where each clan stands, the floors it climbed in all,
/// and who its climbers are.
struct Contest {
    open: climb::Model,
    standings: Vec<Standing>,
    climbed: HashMap<String, i64>,
    known: HashMap<String, Known>,
}

impl Contest {
    async fn of(db: &ADb, guild_id: &str, open: climb::Model) -> Result<Self, DbErr> {
        let (mut standings, climbed) =
            tokio::try_join!(standings(db, &open.id), floors_climbed(db, &open.id))?;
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
        Ok(Self {
            open,
            standings,
            climbed,
            known,
        })
    }

    /// The climb as the page reads it, with the `names` of the clans.
    fn shown<'a>(
        &'a self,
        names: &'a HashMap<String, String>,
        milestones: [i32; 3],
    ) -> CurrentClimb<'a> {
        let standings = (1..).zip(&self.standings).map(|(rank, standing)| {
            let climbers = standing.climbers.iter().map(|(user_id, floors)| {
                let name = self.known.get(user_id).and_then(Known::name);
                ClanClimber {
                    user_id,
                    floors: *floors,
                    display_name: name.unwrap_or(user_id),
                }
            });
            let total = self.climbed.get(&standing.clan_id).copied().unwrap_or(0);
            let is_reached = |milestone: &i32| total >= i64::from(*milestone);
            let name = names.get(&standing.clan_id).map(String::as_str);
            ShownClan {
                clan_id: &standing.clan_id,
                name: name.unwrap_or_default(),
                floors: standing.floors,
                rank,
                climbers: climbers.collect(),
                total_floors: total,
                milestones: milestones.into_iter().filter(is_reached).count(),
            }
        });
        CurrentClimb {
            starts_at: iso_date(&self.open.starts_at),
            ends_at: iso_date(&self.open.ends_at),
            standings: standings.collect(),
        }
    }
}

/// The floors each clan climbed in all, those of the climbs under way
/// included: someone on the third floor climbed two.
pub(super) async fn floors_climbed(
    db: &ADb,
    climb_id: &str,
) -> Result<HashMap<String, i64>, DbErr> {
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
pub struct ClanAnswer<'a> {
    pub settings: &'a Settings<'a>,
    pub clans_enabled: bool,
    pub current: Option<CurrentClimb<'a>>,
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
pub struct CurrentClimb<'a> {
    pub starts_at: String,
    pub ends_at: String,
    pub standings: Vec<ShownClan<'a>>,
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
    let climb_data_id = data_server_of(db, guild_id, climb::Entity).await;

    let climb_that_is = |status: &str| {
        search!(climb::Entity =>
            GuildId eq climb_data_id.as_str(), Status eq status, desc StartsAt)
        .first(db)
    };
    let clans = search!(clan::Entity => GuildId eq data_id.as_str())
        .into_select()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name])
        .into_tuple::<(String, String)>()
        .all(db);
    // The settings and the clans being on are the server's own.
    let has_clans = read_column::<guild::Entity, bool>(
        db,
        guild::Column::ClansEnabled,
        (guild::Column::Id, guild_id),
    );
    let (settings, has_clans, open, last, clans, zone) = tokio::try_join!(
        search!(tower::Entity => GuildId eq guild_id.to_string()).first(db),
        has_clans,
        climb_that_is("OPEN"),
        climb_that_is("CLOSED"),
        clans,
        reading_zone(db, guild_id, ""),
    )?;
    let settings = Settings::of(settings.as_ref());

    let next = open.is_none().then(|| settings.next_opening(zone));
    let contest = match open {
        Some(open) => Some(Contest::of(db, guild_id, open).await?),
        None => None,
    };
    let names: HashMap<String, String> = clans.into_iter().collect();
    let current = contest.as_ref();
    let current = current.map(|contest| contest.shown(&names, settings.milestones));
    let last = last.map(|last| ClanSeason {
        starts_at: iso_date(&last.starts_at),
        ends_at: iso_date(&last.ends_at),
        results: last.results,
    });
    Ok(Json(ClanAnswer {
        settings: &settings,
        clans_enabled: has_clans.unwrap_or(false),
        current,
        last,
        next_opens_at: next.as_ref().map(iso_date),
    })
    .into_response())
}
