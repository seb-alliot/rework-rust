//! The tower a climb is played in: the one of the server, or the one its clans climb once
//! a week (`getTowerConfig` and `getTowerPlayConfig`).
use std::sync::{Mutex, PoisonError};

use runique::prelude::{serde_json::json, *};
use runique::sea_orm::{IdenStatic, Iterable};

use super::{Mode, unreadable};
use crate::tower::{
    clan::Settings,
    floors::{self, Floor as DrawnFloor},
    floors_of,
    settings::{TowerRules, of_tower},
    simulation,
};
use entities_games::{
    economy_config::Model as Game, rpg_clan_tower_config as clan_tower, rpg_tower_config as tower,
};
use guild_rpg::tower::{map::Floor, rules::ClimbRules};

/// The towers whose floors are remembered.
const MOST_KEPT: usize = 500;

pub type Floors = Arc<Vec<Floor>>;

/// The kind of tower, then its server.
type TowerKey = (&'static str, String);

/// The floors last read of each tower, and when they had been drawn.
static FLOORS: LazyLock<Mutex<HashMap<TowerKey, (NaiveDateTime, Floors)>>> =
    LazyLock::new(Mutex::default);

/// A table that holds drawn floors: megabytes for a large tower, read again only once they
/// changed.
trait HoldsFloors: EntityTrait {
    const NAME: &'static str;
    const OWNER: Self::Column;
    /// The columns the floors are in.
    const HEAVY: &'static [Self::Column];

    fn drawn_at(row: &Self::Model) -> NaiveDateTime;
    fn drawn_in(row: &Self::Model) -> Vec<DrawnFloor>;
}

impl HoldsFloors for tower::Entity {
    const NAME: &'static str = "tower";
    const OWNER: Self::Column = tower::Column::GuildId;
    const HEAVY: &'static [Self::Column] = &[tower::Column::Layouts, tower::Column::Layout];

    fn drawn_at(row: &Self::Model) -> NaiveDateTime {
        row.floors_updated_at
    }

    fn drawn_in(row: &Self::Model) -> Vec<DrawnFloor> {
        floors_of(row)
    }
}

impl HoldsFloors for clan_tower::Entity {
    const NAME: &'static str = "clan";
    const OWNER: Self::Column = clan_tower::Column::GuildId;
    const HEAVY: &'static [Self::Column] = &[clan_tower::Column::Layouts];

    fn drawn_at(row: &Self::Model) -> NaiveDateTime {
        row.floors_updated_at
    }

    fn drawn_in(row: &Self::Model) -> Vec<DrawnFloor> {
        floors::read(row.layouts.as_array().map_or(&[], Vec::as_slice))
    }
}

/// The row of a server, without the floors it holds.
async fn settings_of<T: HoldsFloors>(db: &ADb, guild_id: &str) -> Result<Option<T::Model>, DbErr> {
    let light = T::Column::iter().filter(|column| {
        T::HEAVY
            .iter()
            .all(|heavy| heavy.as_str() != column.as_str())
    });
    let mut row = T::find()
        .filter(T::OWNER.eq(guild_id))
        .select_only()
        .columns(light);
    for heavy in T::HEAVY {
        row = row.expr_as(Expr::value(json!([])), heavy.as_str());
    }
    row.into_model::<T::Model>().one(db).await
}

/// The settings of the tower of the clans. They are the server's own in a network.
pub(in crate::tower) async fn clan_settings_of(
    db: &ADb,
    guild_id: &str,
) -> Result<Option<clan_tower::Model>, DbErr> {
    settings_of::<clan_tower::Entity>(db, guild_id).await
}

/// The row of a server without its floors, and the floors themselves.
async fn read<T: HoldsFloors>(
    db: &ADb,
    guild_id: &str,
) -> Result<(Option<T::Model>, Floors), DbErr> {
    let Some(row) = settings_of::<T>(db, guild_id).await? else {
        return Ok((None, Floors::default()));
    };
    let drawn_at = T::drawn_at(&row);
    let key = (T::NAME, guild_id.to_string());
    if let Some(floors) = remembered(&key, drawn_at) {
        return Ok((Some(row), floors));
    }
    let drawn = T::find().filter(T::OWNER.eq(guild_id)).one(db).await?;
    let drawn = drawn.map(|whole| T::drawn_in(&whole)).unwrap_or_default();
    // Both read the same names, as in the simulation of the dashboard.
    let drawn = serde_json::to_value(&drawn).map_err(unreadable)?;
    let floors: Floors = Arc::new(serde_json::from_value(drawn).map_err(unreadable)?);
    let mut known = FLOORS.lock().unwrap_or_else(PoisonError::into_inner);
    if known.len() >= MOST_KEPT
        && let Some(one) = known.keys().next().cloned()
    {
        known.remove(&one);
    }
    known.insert(key, (drawn_at, Arc::clone(&floors)));
    Ok((Some(row), floors))
}

fn remembered(key: &(&'static str, String), drawn_at: NaiveDateTime) -> Option<Floors> {
    let known = FLOORS.lock().unwrap_or_else(PoisonError::into_inner);
    let (read, floors) = known.get(key)?;
    (*read == drawn_at).then(|| Arc::clone(floors))
}

/// The tower as its climbs find it now. Its settings are those of the server the player is
/// on, never shared inside a network.
#[derive(Clone)]
pub struct PlayedTower {
    row: Option<tower::Model>,
    /// The tower of the clans, `Some(None)` when the server never set it.
    clans: Option<Option<clan_tower::Model>>,
    pub floors: Floors,
}

impl PlayedTower {
    pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let (row, floors) = read::<tower::Entity>(db, guild_id).await?;
        Ok(Self {
            row,
            clans: None,
            floors,
        })
    }

    /// The one of the clans: their floors, and nothing that leaves the week.
    pub async fn of_clans(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let (plain, (clans, floors)) = tokio::try_join!(
            Self::of_server(db, guild_id),
            read::<clan_tower::Entity>(db, guild_id),
        )?;
        Ok(Self {
            clans: Some(clans),
            floors,
            ..plain
        })
    }

    pub async fn of_mode(db: &ADb, guild_id: &str, mode: Mode) -> Result<Self, DbErr> {
        if mode == Mode::Clan {
            Self::of_clans(db, guild_id).await
        } else {
            Self::of_server(db, guild_id).await
        }
    }

    /// Whether the module, the game and the Tower are all on.
    pub fn is_open(&self, game: &Game) -> bool {
        game.enabled && game.rpg_enabled && self.rules().enabled
    }

    /// The settings the climbs follow and the screens show.
    pub fn rules(&self) -> TowerRules<'_> {
        let mut rules = of_tower(self.row.as_ref());
        if let Some(clans) = &self.clans {
            let clans = Settings::of(clans.as_ref());
            rules.name = clans.name;
            rules.floors_after = clans.floors_after;
            rules.generated_fog = clans.generated_fog;
            rules.shards_per_floor = 0;
            rules.shards_per_room = 0;
        }
        rules
    }

    /// The same, as a new climb keeps them.
    pub(super) fn climb_rules(&self) -> Result<ClimbRules, DbErr> {
        simulation::climb_rules(&self.rules()).map_err(unreadable)
    }

    /// The gold of the common fountain, which the clans have no part in.
    pub fn fountain_gold(&self) -> i32 {
        let row = self.row.as_ref().filter(|_| self.clans.is_none());
        row.map_or(0, |row| row.fountain_gold)
    }

    /// The start of the season; 1970 on a server that set nothing.
    pub fn season_started_at(&self) -> NaiveDateTime {
        let row = self.row.as_ref();
        row.map(|row| row.season_started_at).unwrap_or_default()
    }
}
