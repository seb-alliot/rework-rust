//! `GET /archipelago/chart`: what moves or is written on the map, and only what the crew
//! discovered. The bot paints the ground under it (`archipelagoChart.ts`): the places are
//! those of its drawings.
use runique::{
    chrono::Datelike,
    prelude::{serde_json::Value, *},
};

use super::{
    boats::{self, Boat},
    enter, enter_to_manage,
    explored::Explored,
    hexagons::Cell,
    prowlers::{Foe, Prowlers},
    refused,
    sea::{Ground, Island, Water},
};
use base_database::{data_server::data_server, db::read_column};
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::access::InGuild;

/// From the middle of a cell to one of its corners, in units of the drawing.
const HEXAGON: f64 = 44.0;
/// The sea is seen from a little aside.
const TILT: f64 = 0.8;
/// What floats, a kraken and the light of a lighthouse, below the middle of their cell.
const AFLOAT: f64 = 10.0;
const KRAKEN: f64 = 16.0;
const LANTERN: f64 = 2.0 - 54.0 * 1.05;
/// The relief of an island, from its center: it has seven cells, or one.
const WIDE_RELIEF: f64 = 136.0;
const NARROW_RELIEF: f64 = 62.0;
/// What the name of the town goes down to leave its harbor in sight.
const HARBOR: f64 = 32.0;

/// `?fog=off`: the whole sea, which would spoil the game of the players.
#[derive(Default, Deserialize)]
pub struct Asked {
    #[serde(default)]
    pub fog: String,
}

/// A place, in fractions of the width and of the height of the map.
#[derive(Serialize)]
struct Place {
    x: f64,
    y: f64,
}

#[derive(Serialize)]
struct Placed<T> {
    #[serde(flatten)]
    shown: T,
    #[serde(flatten)]
    place: Place,
}

#[derive(Serialize)]
struct ShownIsland {
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownBoat {
    user_id: String,
    name: String,
    colors: [&'static str; 2],
    pet: Option<Value>,
    decor: Value,
    more: Option<usize>,
}

#[derive(Serialize)]
struct ShownKraken {
    left: i64,
    total: i64,
}

#[derive(Serialize)]
struct ShownFoe {
    kind: Foe,
}

#[derive(Serialize)]
struct Life {
    /// Changes when the ground is to be painted again.
    revision: String,
    /// The width of the map for a height of one.
    ratio: f64,
    /// The width of a cell, in fractions of that of the map.
    cell: f64,
    islands: Vec<Placed<ShownIsland>>,
    boats: Vec<Placed<ShownBoat>>,
    krakens: Vec<Placed<ShownKraken>>,
    foes: Vec<Placed<ShownFoe>>,
    whale: Option<Place>,
    storms: Vec<Place>,
    beacons: Vec<Place>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let is_revealed = asked.fog == "off";
    if is_revealed {
        enter_to_manage(db, &member).await?;
    } else {
        enter(db, &member).await?;
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let zone = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, guild_id),
    );
    let (explored, zone) = tokio::try_join!(Explored::last(db, &data_id), zone)?;
    let Some(mut explored) = explored else {
        let status = StatusCode::NOT_FOUND;
        return Err(refused(status, "api.archipelago_no_sea", "arc_no_sea"));
    };
    if is_revealed {
        explored.discovered = explored.sea.cells.keys().copied().collect();
    }
    let is_shown = |cell: Cell| explored.discovered.contains(&cell);
    let boats = boats::on_map(db, &data_id, &explored.row.id, is_shown).await?;

    let now = Utc::now();
    let today = now.with_timezone(&zone_of(zone.as_deref())).date_naive();
    let prowlers = Prowlers::of(&explored.sea, today, now.timestamp_millis());
    Ok(Json(Life::of(&explored, boats, prowlers, today)).into_response())
}

/// The whole map, the start in its middle.
struct Frame {
    width: f64,
    height: f64,
}

impl Frame {
    fn of(radius: i32) -> Self {
        let reach = f64::from(radius);
        Self {
            width: HEXAGON * 3f64.sqrt() * (reach * 2.0 + 1.0),
            height: HEXAGON * TILT * (reach * 3.0 + 2.0),
        }
    }

    /// `offset` from the middle of `cell`.
    fn place(&self, cell: Cell, offset: (f64, f64)) -> Place {
        let (q, r) = (f64::from(cell.q), f64::from(cell.r));
        let x = HEXAGON * 3f64.sqrt() * (q + r / 2.0) + offset.0;
        let y = HEXAGON * 1.5 * TILT * r + offset.1;
        Place {
            x: x / self.width + 0.5,
            y: y / self.height + 0.5,
        }
    }
}

impl Life {
    fn of(explored: &Explored, boats: Vec<Boat>, prowlers: Prowlers, today: NaiveDate) -> Self {
        let sea = &explored.sea;
        let frame = Frame::of(sea.size.rules().radius);
        let below = |cell: Cell, offset: f64| frame.place(cell, (0.0, offset));
        let is_known = |cell: &Cell| explored.discovered.contains(cell);
        let stage = explored.town_stage();
        let islands = known_islands(explored);

        let krakens: Vec<_> = explored
            .krakens
            .iter()
            .filter(|kraken| kraken.left > 0 && is_known(&kraken.lair))
            .map(|kraken| Placed {
                shown: ShownKraken {
                    left: kraken.left,
                    total: kraken.total,
                },
                place: below(kraken.lair, KRAKEN),
            })
            .collect();
        let looted: HashSet<_> = explored.row.looted.iter().flatten().collect();
        let revision = format!(
            "{}-{}-{}-{}-{}-{}-{stage}-{}",
            sea.name,
            sea.size.name(),
            explored.discovered.len(),
            explored.lit.len(),
            looted.len(),
            krakens.len(),
            feast_of(today),
        );

        // The lowest ones hide those behind them.
        let mut boats: Vec<_> = boats
            .into_iter()
            .map(|boat| Placed {
                place: frame.place(boat.cell, boat.offset),
                shown: ShownBoat {
                    user_id: boat.user_id,
                    name: boat.name,
                    colors: boat.colors,
                    pet: boat.pet,
                    decor: boat.decor,
                    more: boat.more,
                },
            })
            .collect();
        boats.sort_by(|one, other| one.place.y.total_cmp(&other.place.y));

        let storms = sea
            .cells
            .iter()
            .filter(|(cell, ground)| **ground == Ground::Sea(Water::Storm) && is_known(cell))
            .map(|(cell, _)| below(*cell, 0.0));
        Self {
            revision,
            ratio: frame.width / frame.height,
            cell: HEXAGON * 3f64.sqrt() / frame.width,
            krakens,
            boats,
            foes: prowlers
                .foes
                .into_iter()
                .filter(|(_, cell)| is_known(cell))
                .map(|(kind, cell)| Placed {
                    shown: ShownFoe { kind },
                    place: below(cell, AFLOAT),
                })
                .collect(),
            whale: prowlers
                .whale
                .filter(is_known)
                .map(|cell| below(cell, AFLOAT)),
            storms: storms.collect(),
            beacons: islands
                .iter()
                .filter(|(rank, _)| explored.lit.contains(rank))
                .map(|(_, island)| below(island.center, LANTERN))
                .collect(),
            islands: islands
                .iter()
                .map(|(rank, island)| Placed {
                    shown: ShownIsland {
                        name: island.name.clone(),
                    },
                    place: below(island.center, name_offset(island, *rank == 0 && stage > 0)),
                })
                .collect(),
        }
    }
}

/// The islands with a discovered cell, and their rank, in the order they are met.
fn known_islands(explored: &Explored) -> Vec<(usize, &Island)> {
    let mut seen = HashSet::new();
    let known = explored.sea.cells.iter().filter_map(|(cell, ground)| {
        let Ground::Land(rank) = *ground else {
            return None;
        };
        let is_new = explored.discovered.contains(cell) && seen.insert(rank);
        is_new.then_some((rank, explored.sea.islands.get(rank)?))
    });
    known.collect()
}

fn name_offset(island: &Island, has_harbor: bool) -> f64 {
    let relief = if island.radius() > 0 {
        WIDE_RELIEF
    } else {
        NARROW_RELIEF
    };
    relief * 0.62 + if has_harbor { HARBOR } else { 0.0 }
}

/// The feast that dresses the islands, empty on an ordinary day.
fn feast_of(day: NaiveDate) -> &'static str {
    match (day.month(), day.day()) {
        (6, 21..) | (7 | 8, _) => "SUMMER",
        (10, 24..) | (11, ..=2) => "HALLOWEEN",
        (12, 15..) | (1, ..=5) => "CHRISTMAS",
        _ => "",
    }
}
