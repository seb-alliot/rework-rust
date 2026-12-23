//! `GET /economy/tower/clan`: the tower the clans climb against each other
//! once a week, its settings, the climb under way and how the last one ended.
use std::ops::RangeInclusive;

use chrono::{Datelike, Days, NaiveDate};
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{PICTURE, floors};
use crate::{
    common::{
        db::{now, read_column},
        format::iso_date,
        response::Failure,
        sent_values::{clamped, cut},
    },
    discord::present_members::{Known, known_members},
    entities::{
        clan, guild,
        rpg_clan_tower_config::{self as tower, ActiveModel, Model},
        rpg_clan_tower_conquest as conquest, rpg_clan_tower_event as climb, rpg_tower_run as run,
    },
    guild::{
        access::InGuild, analytics::report_schedules::instant_of, economy::enter,
        members::member_profile::reading_zone, network::data_server,
    },
};

const USUAL_NAME: &str = "Tour de clan";
const LONGEST_NAME: usize = 40;
const PODIUM: usize = 3;
const USUAL_PODIUM: [i32; PODIUM] = [150, 100, 50];
const USUAL_MILESTONES: [i32; 3] = [10, 25, 50];
const SATURDAY: i32 = 6;
const USUAL_HOUR: i32 = 18;
const CLIMBERS_SHOWN: usize = 3;

const WEEKDAY: RangeInclusive<i32> = 0..=6;
const HOUR: RangeInclusive<i32> = 0..=23;
const DURATION: RangeInclusive<i32> = 24..=96;
const POINTS: RangeInclusive<i32> = 0..=1000;
const PODIUM_POINTS: RangeInclusive<i32> = 0..=100_000;
const MILESTONE: RangeInclusive<i32> = 1..=10_000;

fn within(number: i32, limits: RangeInclusive<i32>) -> i32 {
    Ord::clamp(number, *limits.start(), *limits.end())
}

/// The settings of the tower, read again as the bot reads them
/// (`rpgClanTowerPolicy.ts`).
pub(super) struct Settings {
    weekday: i32,
    hour: i32,
    /// The floors a clan climbs together to earn each bonus.
    milestones: [i32; 3],
    pub(super) shown: Value,
}

/// The first three numbers of `written` within `limits`, 0 for a missing one.
fn three(written: Option<&Vec<i32>>, limits: RangeInclusive<i32>) -> [i32; 3] {
    let written = written.map(Vec::as_slice).unwrap_or_default();
    [0, 1, 2].map(|at| {
        let number = written.get(at).copied();
        number.map_or(0, |number| within(number, limits.clone()))
    })
}

/// Milestones that don't go up are refused as a whole.
fn milestones(written: Option<&Vec<i32>>) -> [i32; 3] {
    let milestones = three(written, MILESTONE);
    if go_up(milestones) {
        milestones
    } else {
        USUAL_MILESTONES
    }
}

fn go_up(milestones: [i32; 3]) -> bool {
    milestones[0] > 0 && milestones.is_sorted_by(|a, b| a < b)
}

fn channel(written: &str) -> Option<&str> {
    let is_one =
        (5..=25).contains(&written.len()) && written.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then_some(written)
}

impl Settings {
    pub(super) fn of(tower: Option<&Model>) -> Self {
        let Some(tower) = tower else {
            return Self {
                weekday: SATURDAY,
                hour: USUAL_HOUR,
                milestones: USUAL_MILESTONES,
                shown: json!({
                    "enabled": false,
                    "name": USUAL_NAME,
                    "floorsAfter": floors::after(""),
                    "generatedFog": true,
                    "weekday": SATURDAY,
                    "hour": USUAL_HOUR,
                    "durationHours": 48,
                    "pointsPerFloor": 10,
                    "podiumPoints": USUAL_PODIUM,
                    "milestones": USUAL_MILESTONES,
                    "announceChannelId": null,
                    "floors": [],
                }),
            };
        };
        let name = cut(tower.name.trim(), LONGEST_NAME);
        let channel_id = tower.announce_channel_id.as_deref().and_then(channel);
        let weekday = within(tower.weekday, WEEKDAY);
        let hour = within(tower.hour, HOUR);
        let milestones = milestones(tower.milestones.as_ref());
        let drawn = floors::read(&tower.layouts);
        Self {
            weekday,
            hour,
            milestones,
            shown: json!({
                "enabled": tower.enabled,
                "name": if name.is_empty() { USUAL_NAME } else { name },
                "floorsAfter": floors::after(&tower.floors_after),
                "generatedFog": tower.generated_fog,
                "weekday": weekday,
                "hour": hour,
                "durationHours": within(tower.duration_hours, DURATION),
                "pointsPerFloor": within(tower.points_per_floor, POINTS),
                "podiumPoints": three(tower.podium_points.as_ref(), PODIUM_POINTS),
                "milestones": milestones,
                "announceChannelId": channel_id,
                "floors": floors::shown(&drawn),
            }),
        }
    }

    /// These settings with what the page sends: one it leaves out, or that
    /// can't be read, stays. `None` when the milestones don't go up, as they
    /// would otherwise seem to be saved.
    pub(super) fn changed_by(&self, sent: &Value) -> Option<ActiveModel> {
        let field = |key: &str| sent.get(key);
        let words = |key: &str| {
            let word = field(key).and_then(Value::as_str);
            word.or(self.shown[key].as_str()).unwrap_or_default()
        };
        let whole = |key: &str, limits| {
            let before = self.shown[key].as_i64().unwrap_or_default();
            clamped(field(key), limits, before as i32)
        };
        let is_on = |key: &str| {
            let before = self.shown[key].as_bool();
            Set(field(key).and_then(Value::as_bool).or(before) == Some(true))
        };
        let each = |list: &[Value], limits: RangeInclusive<i32>| {
            [0, 1, 2].map(|at| clamped(list.get(at), limits.clone(), 0))
        };

        let milestones = match field("milestones") {
            None => self.milestones,
            Some(sent) => {
                let sent = sent.as_array().filter(|sent| sent.len() == 3)?;
                Some(each(sent, MILESTONE)).filter(|sent| go_up(*sent))?
            }
        };
        let podium = field("podiumPoints").and_then(Value::as_array);
        let podium = podium.or(self.shown["podiumPoints"].as_array());
        let podium = podium.map(Vec::as_slice).unwrap_or_default();
        let name = cut(words("name").trim(), LONGEST_NAME);
        let name = if name.is_empty() { USUAL_NAME } else { name };
        let after = field("floorsAfter")
            .and_then(Value::as_str)
            .filter(|after| floors::after(after) == *after);
        let after = after.or(self.shown["floorsAfter"].as_str());
        let channel_id = field("announceChannelId").unwrap_or(&self.shown["announceChannelId"]);
        Some(ActiveModel {
            enabled: is_on("enabled"),
            name: Set(name.to_string()),
            floors_after: Set(floors::after(after.unwrap_or_default()).to_string()),
            generated_fog: is_on("generatedFog"),
            weekday: Set(whole("weekday", WEEKDAY)),
            hour: Set(whole("hour", HOUR)),
            duration_hours: Set(whole("durationHours", DURATION)),
            points_per_floor: Set(whole("pointsPerFloor", POINTS)),
            podium_points: Set(Some(each(podium, PODIUM_POINTS).to_vec())),
            milestones: Set(Some(milestones.to_vec())),
            announce_channel_id: Set(channel_id.as_str().and_then(channel).map(str::to_string)),
            ..Default::default()
        })
    }

    /// When the next climb opens, at the hour of the server's time zone.
    fn next_opening(&self, zone: Tz) -> NaiveDateTime {
        let now = now();
        let today = now.and_utc().with_timezone(&zone).date_naive();
        let weekday = today.weekday().num_days_from_sunday() as i32;
        let days = (self.weekday - weekday).rem_euclid(7).unsigned_abs();
        let opening = |day: NaiveDate| instant_of(zone, day, self.hour);
        let day = today + Days::new(u64::from(days));
        let soonest = opening(day);
        // Today's hour may have gone by.
        if soonest > now {
            soonest
        } else {
            opening(day + Days::new(7))
        }
    }
}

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
async fn climbed(db: &ADb, climb_id: &str) -> Result<HashMap<String, i64>, DbErr> {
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
            let (conquests, climbed) = tokio::try_join!(conquests, climbed(db, &open.id))?;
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
            let standings: Vec<Value> = (1..)
                .zip(&standings)
                .map(|(rank, standing): (i32, &Standing)| {
                    let climbers: Vec<Value> = standing
                        .climbers
                        .iter()
                        .map(|(user_id, floors)| {
                            let name = known.get(user_id).and_then(Known::name);
                            json!({
                                "userId": user_id,
                                "floors": floors,
                                "displayName": name.unwrap_or(user_id),
                            })
                        })
                        .collect();
                    let total = climbed.get(&standing.clan_id).copied().unwrap_or(0);
                    let is_reached = |milestone: &&i32| total >= i64::from(**milestone);
                    let name = names.get(&standing.clan_id).map(String::as_str);
                    json!({
                        "clanId": standing.clan_id,
                        "name": name.unwrap_or_default(),
                        "floors": standing.floors,
                        "rank": rank,
                        "climbers": climbers,
                        "totalFloors": total,
                        "milestones": settings.milestones.iter().filter(is_reached).count(),
                    })
                })
                .collect();
            json!({
                "startsAt": iso_date(&open.starts_at),
                "endsAt": iso_date(&open.ends_at),
                "standings": standings,
            })
        }
    };
    let last = last.map(|last| {
        json!({
            "startsAt": iso_date(&last.starts_at),
            "endsAt": iso_date(&last.ends_at),
            "results": last.results,
        })
    });
    let next = open.is_none().then(|| settings.next_opening(zone));
    Ok(Json(json!({
        "settings": settings.shown,
        "clansEnabled": has_clans.unwrap_or(false),
        "current": current,
        "last": last,
        "nextOpensAt": next.as_ref().map(iso_date),
    }))
    .into_response())
}
