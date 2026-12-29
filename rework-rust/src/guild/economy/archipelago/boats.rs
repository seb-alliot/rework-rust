//! The boats on the map: those who sailed lately, moored side by side when they share a
//! cell.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    utils::aliases::ADb,
};

use super::hexagons::Cell;
use base_database::db::now;
use entities_games::archipelago_sailor as sailor;
use entities_servers::member_profile as profile;

const SAILED_WITHIN: TimeDelta = TimeDelta::days(7);
const MOST_BOATS: u64 = 60;
const LONGEST_NAME: usize = 18;

/// A color in the sun, then in the shade.
type Colors = [&'static str; 2];
const CORAL: Colors = ["#f2705d", "#d4533f"];
const AMBER: Colors = ["#ffc857", "#e0a53a"];
const AZURE: Colors = ["#5f9fe0", "#447fbd"];
const VIOLET: Colors = ["#a98be0", "#8a6bc4"];
const MINT: Colors = ["#5cc9a7", "#3fa587"];
/// Those a sailor picks from.
const SAILS: [Colors; 5] = [CORAL, AMBER, AZURE, VIOLET, MINT];
/// Those of the sailors who picked none.
const USUAL_SAILS: [Colors; 4] = [AZURE, AMBER, VIOLET, MINT];

/// Where the boats of one cell are, around its middle; no more of them are drawn.
const MOORINGS: [(f64, f64); 4] = [(-24.0, -12.0), (25.0, -10.0), (-22.0, 16.0), (24.0, 16.0)];
/// Where the first one is.
const ALONE: (f64, f64) = (0.0, 4.0);

pub(super) struct Boat {
    pub(super) user_id: String,
    pub(super) name: String,
    pub(super) colors: Colors,
    pub(super) pet: Option<Value>,
    pub(super) decor: Value,
    /// The other boats of the cell, for the first one only: its label counts them.
    pub(super) more: Option<usize>,
    pub(super) cell: Cell,
    /// From the middle of the cell.
    pub(super) offset: (f64, f64),
}

/// The boats on the cells `is_shown` accepts, the latest to have sailed first.
pub(super) async fn on_map(
    db: &ADb,
    data_id: &str,
    sea_id: &str,
    is_shown: impl Fn(Cell) -> bool,
) -> Result<Vec<Boat>, DbErr> {
    let since = now() - SAILED_WITHIN;
    let crew: Vec<(String, String, Value)> = search!(sailor::Entity =>
        SeaId eq sea_id, LastActionAt gte since, desc LastActionAt)
    .limit(MOST_BOATS)
    .into_select()
    .select_only()
    .columns([
        sailor::Column::UserId,
        sailor::Column::Position,
        sailor::Column::Ship,
    ])
    .into_tuple()
    .all(db)
    .await?;
    let ids: Vec<&str> = crew.iter().map(|(id, ..)| id.as_str()).collect();
    let mut names = names_of(db, data_id, &ids).await?;

    let mut moored: HashMap<Cell, usize> = HashMap::new();
    let mut boats = Vec::with_capacity(crew.len());
    let shown = crew.into_iter().filter_map(|(user_id, position, ship)| {
        let cell = position
            .parse::<Cell>()
            .ok()
            .filter(|cell| is_shown(*cell))?;
        Some((user_id, cell, ship))
    });
    for (rank, (user_id, cell, mut ship)) in shown.enumerate() {
        let before = moored.entry(cell).or_default();
        let mooring = MOORINGS.get(*before).copied();
        let is_first = *before == 0;
        *before += 1;
        let Some(mooring) = mooring else { continue };
        let name = names.remove(&user_id);
        boats.push(Boat {
            name: shortened(name.unwrap_or_else(|| user_id.clone())),
            user_id,
            colors: sails_of(&ship).unwrap_or(USUAL_SAILS[rank % USUAL_SAILS.len()]),
            pet: taken(&mut ship, "pet").filter(|pet| !pet.is_null()),
            decor: taken(&mut ship, "decor")
                .filter(Value::is_object)
                .unwrap_or_else(|| Value::Object(Map::new())),
            more: is_first.then_some(0),
            cell,
            offset: if is_first { ALONE } else { mooring },
        });
    }
    for boat in &mut boats {
        if let Some(more) = &mut boat.more {
            *more = moored[&boat.cell] - 1;
        }
    }
    Ok(boats)
}

fn taken(ship: &mut Value, name: &str) -> Option<Value> {
    ship.get_mut(name).map(Value::take)
}

fn sails_of(ship: &Value) -> Option<Colors> {
    let picked = usize::try_from(ship["sail"].as_u64()?).ok()?;
    SAILS.get(picked).copied()
}

/// The names the members show, without asking Discord: the map is read often.
async fn names_of(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, String>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let profiles: Vec<(String, Option<String>, Option<String>, Option<String>)> =
        search!(profile::Entity => GuildId eq data_id, UserId in (user_ids))
            .into_select()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::GlobalName,
                profile::Column::Username,
            ])
            .into_tuple()
            .all(db)
            .await?;
    let named = profiles
        .into_iter()
        .filter_map(|(id, shown, global, account)| {
            let mut names = [shown, global, account].into_iter().flatten();
            Some((id, names.find(|name| !name.is_empty())?))
        });
    Ok(named.collect())
}

fn shortened(name: String) -> String {
    if name.chars().count() <= LONGEST_NAME {
        return name;
    }
    name.chars().take(LONGEST_NAME - 1).chain(['…']).collect()
}
