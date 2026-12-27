//! What the climbs already played tell: where people fall, to what, and how
//! each drawn floor fares.
mod answers;

pub use answers::{DeadliestFloor, ListedKiller, PlayedFloor, ShownInsights};
use std::cmp::Reverse;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, Query as Statement};

use super::floors::{Floor, Place};
use entities_games::rpg_tower_run::{Column, Entity};

const CLASSIC: &str = "CLASSIC";
const DEAD: &str = "DEAD";
const LEFT: &str = "LEFT";
const MOST_KILLERS: u64 = 3;

fn texts(prints: &[String]) -> impl Iterator<Item = &str> {
    prints.iter().map(String::as_str)
}

/// The climbs of the usual tower that ended.
fn finished(data_id: &str) -> Select<Entity> {
    Entity::find()
        .select_only()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Mode.eq(CLASSIC))
        .filter(Column::Status.is_in([DEAD, LEFT]))
}

/// The deaths by the print of a floor, then by room.
pub(super) type Deaths = HashMap<String, HashMap<String, i64>>;

/// How many died in each room of the drawn floors, whatever the kind of
/// climb.
pub(super) async fn deaths_by_room(
    db: &ADb,
    data_id: &str,
    prints: &[String],
) -> Result<Deaths, DbErr> {
    let mut floors = Deaths::new();
    if prints.is_empty() {
        return Ok(floors);
    }
    let deaths: Vec<(String, String, i64)> = Entity::find()
        .select_only()
        .columns([Column::DeathFloorKey, Column::DeathRoom])
        .column_as(Column::Id.count(), "deaths")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(DEAD))
        .filter(Column::DeathFloorKey.is_in(texts(prints)))
        .filter(Column::DeathRoom.is_not_null())
        .group_by(Column::DeathFloorKey)
        .group_by(Column::DeathRoom)
        .into_tuple()
        .all(db)
        .await?;
    for (print, room, deaths) in deaths {
        if print.is_empty() || room.is_empty() {
            continue;
        }
        floors.entry(print).or_default().insert(room, deaths);
    }
    Ok(floors)
}

/// How often each drawn floor was reached, and how the climbs that stopped on
/// it ended.
struct Fates {
    arrivals: HashMap<String, i64>,
    ends: HashMap<String, Ends>,
}

/// The climbs that stopped on a floor.
#[derive(Clone, Copy, Default)]
struct Ends {
    deaths: i64,
    left: i64,
}

impl Fates {
    async fn read(db: &ADb, data_id: &str, prints: &[String]) -> Result<Self, DbErr> {
        if prints.is_empty() {
            return Ok(Self {
                arrivals: HashMap::new(),
                ends: HashMap::new(),
            });
        }
        let climbed = || Expr::col(Column::FloorKeys);
        let count = || Func::count(Expr::col(Asterisk));

        // One line for each floor of each climb.
        let each_floor = finished(data_id)
            .expr_as(Func::cust("unnest").arg(climbed()), "print")
            .into_query();
        let arrivals = Statement::select()
            .expr(Expr::col("print"))
            .expr_as(count(), "runs")
            .from_subquery(each_floor, "climbed")
            .and_where(Expr::col("print").is_in(texts(prints)))
            .group_by_col("print")
            .to_owned();

        // The last floor of the list: a print holds no comma.
        let text = Func::cust("array_to_string").args([climbed(), Expr::val(",")]);
        let from_the_end = Func::cust("reverse").arg(Expr::expr(text));
        let last =
            Func::cust("split_part").args([Expr::expr(from_the_end), Expr::val(","), Expr::val(1)]);
        let last_floor = finished(data_id)
            .column(Column::Status)
            .expr_as(Func::cust("reverse").arg(Expr::expr(last)), "print")
            .into_query();
        let ends = Statement::select()
            .expr(Expr::col("print"))
            .expr(Expr::col("status"))
            .expr_as(count(), "runs")
            .from_subquery(last_floor, "ended")
            .and_where(Expr::col("print").is_in(texts(prints)))
            .group_by_col("print")
            .group_by_col("status")
            .to_owned();
        let (arrivals, ends) = tokio::try_join!(db.query_all(&arrivals), db.query_all(&ends))?;

        let arrivals: Result<_, DbErr> = arrivals
            .iter()
            .map(|row| row.try_get_many_by_index::<(String, i64)>())
            .collect();
        let mut ends_of: HashMap<String, Ends> = HashMap::new();
        for row in &ends {
            let (print, status, runs): (String, String, i64) = row.try_get_many_by_index()?;
            let ends = ends_of.entry(print).or_default();
            if status == DEAD {
                ends.deaths = runs;
            } else {
                ends.left = runs;
            }
        }
        Ok(Self {
            arrivals: arrivals?,
            ends: ends_of,
        })
    }

    fn of<'a>(
        &self,
        index: usize,
        floor: &'a Floor,
        place: &'a Place,
        print: &str,
    ) -> PlayedFloor<'a> {
        let arrivals = self.arrivals.get(print).copied().unwrap_or(0);
        let Ends { deaths, left } = self.ends.get(print).copied().unwrap_or_default();
        PlayedFloor {
            index,
            floor: place.floor,
            variant: &place.variant,
            chance: place.chance,
            name: &floor.name,
            arrivals,
            cleared: Ord::max(0, arrivals - deaths - left),
            deaths,
            left,
        }
    }
}

/// The floor that killed the most, a variant counting for itself.
fn deadliest<'a>(
    deaths: &[(i32, Option<String>, i64)],
    floors: &'a [Floor],
    places: &'a [Place],
    prints: &[String],
) -> Option<DeadliestFloor<'a>> {
    // The last one, when two floors were drawn alike.
    let cards: HashMap<&str, usize> = texts(prints).zip(0..).collect();
    let mut deadly: Vec<DeadliestFloor<'a>> = Vec::new();
    for (floor, print, deaths) in deaths {
        let card = print.as_deref().and_then(|print| cards.get(print));
        let variant = card.map_or("", |card| places[*card].variant.as_str());
        match deadly
            .iter_mut()
            .find(|known| known.floor == *floor && known.variant == variant)
        {
            Some(known) => known.deaths += deaths,
            None => deadly.push(DeadliestFloor {
                floor: *floor,
                variant,
                label: String::new(),
                name: card.map_or("", |card| floors[*card].name.as_str()),
                deaths: *deaths,
            }),
        }
    }
    let first = deadly
        .into_iter()
        .min_by_key(|known| (Reverse(known.deaths), known.floor))?;
    let label = if first.variant.is_empty() {
        first.floor.to_string()
    } else {
        format!("{}-{}", first.floor, first.variant)
    };
    Some(DeadliestFloor { label, ..first })
}

/// What the finished climbs say of the settings: the average floor, the share
/// of deaths, what kills the most and where, and the fate of each floor.
pub(super) async fn insights<'a>(
    db: &ADb,
    data_id: &str,
    floors: &'a [Floor],
    places: &'a [Place],
    prints: &[String],
) -> Result<ShownInsights<'a>, DbErr> {
    let ends = finished(data_id)
        .column(Column::Status)
        .column_as(Column::Id.count(), "runs")
        .column_as(Column::FloorsCleared.sum(), "climbed")
        .group_by(Column::Status)
        .into_tuple::<(String, i64, Option<i64>)>()
        .all(db);
    let died = || finished(data_id).filter(Column::Status.eq(DEAD));
    let killers = died()
        .column(Column::KilledBy)
        .column_as(Column::Id.count(), "deaths")
        .filter(Column::KilledBy.is_not_null())
        .group_by(Column::KilledBy)
        .order_by_desc(Column::Id.count())
        .limit(MOST_KILLERS)
        .into_tuple::<(String, i64)>()
        .all(db);
    let deaths = died()
        .columns([Column::Floor, Column::DeathFloorKey])
        .column_as(Column::Id.count(), "deaths")
        .group_by(Column::Floor)
        .group_by(Column::DeathFloorKey)
        .into_tuple::<(i32, Option<String>, i64)>()
        .all(db);
    let fates = Fates::read(db, data_id, prints);
    let (ends, killers, deaths, fates) = tokio::try_join!(ends, killers, deaths, fates)?;

    let runs: i64 = ends.iter().map(|(_, runs, _)| runs).sum();
    let climbed: i64 = ends.iter().filter_map(|(.., climbed)| *climbed).sum();
    let dead = ends.iter().find(|(status, ..)| status == DEAD);
    let dead = dead.map_or(0, |(_, runs, _)| *runs);
    let (average, death_rate) = if runs > 0 {
        let average = climbed as f64 / runs as f64;
        let rate = dead as f64 / runs as f64;
        (
            (average * 10.0).round() / 10.0,
            (rate * 100.0).round() as i64,
        )
    } else {
        (0.0, 0)
    };
    let killers = killers
        .into_iter()
        .map(|(name, deaths)| ListedKiller { name, deaths })
        .collect();
    let cards: Vec<_> = floors
        .iter()
        .zip(places)
        .zip(prints)
        .enumerate()
        .map(|(index, ((floor, place), print))| fates.of(index, floor, place, print))
        .collect();
    Ok(ShownInsights {
        finished_runs: runs,
        average_floor: average,
        death_rate,
        top_killers: killers,
        deadliest_floor: deadliest(&deaths, floors, places, prints),
        cards,
    })
}
