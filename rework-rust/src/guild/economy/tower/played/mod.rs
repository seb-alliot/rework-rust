//! What the climbs already played tell: where people fall, to what, and how
//! each drawn floor fares.
mod answers;

pub use answers::{ListedKiller, PlayedFloor, ShownInsights};
use runique::prelude::serde_json::{Map, Value, json};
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

/// How many died in each room of the drawn floors, whatever the kind of
/// climb: by the print of the floor, then by room.
pub(super) async fn deaths_by_room(
    db: &ADb,
    data_id: &str,
    prints: &[String],
) -> Result<Value, DbErr> {
    let mut floors: Map<String, Value> = Map::new();
    if prints.is_empty() {
        return Ok(Value::Object(floors));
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
        let rooms = floors.entry(print).or_insert_with(|| json!({}));
        rooms[room] = json!(deaths);
    }
    Ok(Value::Object(floors))
}

/// How often each drawn floor was reached, and how the climbs that stopped on
/// it ended.
struct Fates {
    arrivals: HashMap<String, i64>,
    ends: HashMap<(String, String), i64>,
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
        let ends: Result<_, DbErr> = ends
            .iter()
            .map(|row| {
                let (print, status, runs): (String, String, i64) = row.try_get_many_by_index()?;
                Ok(((print, status), runs))
            })
            .collect();
        Ok(Self {
            arrivals: arrivals?,
            ends: ends?,
        })
    }

    fn of(&self, index: usize, floor: &Floor, place: &Place, print: &str) -> PlayedFloor {
        let ended = |how: &str| {
            let end = (print.to_string(), how.to_string());
            self.ends.get(&end).copied().unwrap_or(0)
        };
        let arrivals = self.arrivals.get(print).copied().unwrap_or(0);
        let (deaths, left) = (ended(DEAD), ended(LEFT));
        PlayedFloor {
            index,
            floor: place.floor,
            variant: place.variant.clone(),
            chance: place.chance,
            name: floor.name.clone(),
            arrivals,
            cleared: Ord::max(0, arrivals - deaths - left),
            deaths,
            left,
        }
    }
}

/// The floor that killed the most, a variant counting for itself.
struct Deadly {
    floor: i32,
    variant: String,
    name: String,
    deaths: i64,
}

fn deadliest(
    deaths: Vec<(i32, Option<String>, i64)>,
    floors: &[Floor],
    places: &[Place],
    prints: &[String],
) -> Value {
    let mut deadly: Vec<Deadly> = Vec::new();
    for (floor, print, deaths) in deaths {
        // The last one, when two floors were drawn alike.
        let card = print.and_then(|print| prints.iter().rposition(|known| *known == print));
        let variant = card.map(|card| places[card].variant.as_str());
        let variant = variant.unwrap_or_default();
        match deadly
            .iter_mut()
            .find(|known| known.floor == floor && known.variant == variant)
        {
            Some(known) => known.deaths += deaths,
            None => deadly.push(Deadly {
                floor,
                variant: variant.to_string(),
                name: card
                    .map(|card| floors[card].name.clone())
                    .unwrap_or_default(),
                deaths,
            }),
        }
    }
    deadly.sort_by(|a, b| b.deaths.cmp(&a.deaths).then(a.floor.cmp(&b.floor)));
    let Some(first) = deadly.first() else {
        return Value::Null;
    };
    let label = if first.variant.is_empty() {
        first.floor.to_string()
    } else {
        format!("{}-{}", first.floor, first.variant)
    };
    json!({
        "floor": first.floor,
        "variant": first.variant,
        "label": label,
        "name": first.name,
        "deaths": first.deaths,
    })
}

/// What the finished climbs say of the settings: the average floor, the share
/// of deaths, what kills the most and where, and the fate of each floor.
pub(super) async fn insights(
    db: &ADb,
    data_id: &str,
    floors: &[Floor],
    places: &[Place],
    prints: &[String],
) -> Result<ShownInsights, DbErr> {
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
    let killers: Vec<_> = killers
        .iter()
        .map(|(name, deaths)| ListedKiller {
            name: name.to_string(),
            deaths: *deaths,
        })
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
        deadliest_floor: deadliest(deaths, floors, places, prints),
        cards,
    })
}
