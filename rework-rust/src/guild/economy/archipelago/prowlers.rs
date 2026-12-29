//! What roams a sea: the white whale, the corsairs and the monster of its mood. Their cells
//! follow from the seed and the moment: nothing is stored, and the whole server sees them
//! at the same place (`archipelagoFoes.ts`).
use runique::{chrono::NaiveDate, prelude::Serialize};

use super::{
    hexagons::{Cell, START},
    rules::Theme,
    sea::Sea,
    seeded::Seeded,
};

const WHALE_SALT: u32 = 0x7768_616c;
const CORSAIR_SALT: u32 = 0x636f_7273;
const MONSTER_SALT: u32 = 0x6d6f_6e73;
/// The start stays a quiet harbor.
const FOE_DISTANCE: i32 = 4;
/// The giant crab moves four times a day.
const CRAB_SHIFT_MS: i64 = 6 * 60 * 60 * 1000;

/// The ghost ship of the misty seas isn't one of them: it is only seen from near, never on
/// the map.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Foe {
    Corsair,
    IceGiant,
    GiantCrab,
    LavaSerpent,
}

pub(super) struct Prowlers {
    pub(super) whale: Option<Cell>,
    pub(super) foes: Vec<(Foe, Cell)>,
}

impl Prowlers {
    /// `day`: today on the clock of the server. `now`: in milliseconds.
    pub(super) fn of(sea: &Sea, day: NaiveDate, now: i64) -> Self {
        let day = day.to_string();
        let waters = sea.quiet_waters();
        let grounds: Vec<Cell> = waters
            .iter()
            .copied()
            .filter(|cell| START.distance(*cell) >= FOE_DISTANCE)
            .collect();
        let one_of = |salt: u32, when: &str, cells: &[Cell]| {
            Seeded::of_moment(sea.seed, salt, when).pick(cells)
        };

        let corsairs = (0..sea.size.rules().corsairs)
            .filter_map(|rank| one_of(CORSAIR_SALT + rank, &day, &grounds))
            .map(|cell| (Foe::Corsair, cell));
        let monster = match sea.theme {
            Theme::Ice => Some((Foe::IceGiant, day.clone())),
            Theme::Fire => Some((Foe::LavaSerpent, day.clone())),
            Theme::Coral => {
                let shift = now.div_euclid(CRAB_SHIFT_MS);
                Some((Foe::GiantCrab, shift.to_string()))
            }
            Theme::Sunny | Theme::Mist => None,
        };
        let monster =
            monster.and_then(|(foe, when)| Some((foe, one_of(MONSTER_SALT, &when, &grounds)?)));
        Self {
            whale: one_of(WHALE_SALT, &day, &waters),
            foes: corsairs.chain(monster).collect(),
        }
    }
}
