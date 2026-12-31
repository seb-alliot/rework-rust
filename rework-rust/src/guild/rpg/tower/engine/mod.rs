//! A climb of the Tower, one action at a time (`rpgTowerEngine.ts`). Nothing
//! here reads the database: each action takes the climb as it was kept and
//! gives it back as it became, so that a restart loses nothing.
mod arrival;
mod doors;
pub mod encounter;
mod events;
mod fight;
mod finds;
pub mod notices;
mod opponents;
mod people;
mod play;
mod progress;
mod rooms;
mod spoils;
mod start;
pub mod state;
mod strikes;
mod wanderers;
mod weather;

use std::fmt;

use self::play::Play;
use super::{map::Floor, numbers::foes::FoePool, rules::ClimbRules};
use state::ClimbState;

pub use fight::{is_too_weak_for_auto, may_flee};
pub use finds::GREED;
pub use opponents::FEROCITY;
pub use people::FOUNTAIN_HEAL;
pub use play::{
    FAMINE_HEAL, apply_clan_conquests, climb_stats_of, fighting_stats_of, level_of, mood_of,
    rooms_explored,
};
pub use progress::HEAT_SHARDS;
pub use start::{MOST_POTIONS, NewClimb, new_climb};

/// What a player may ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// A door, a room beside, or an entrance.
    Door(usize),
    Attack,
    Defend,
    Skill(String),
    Potion,
    Equip,
    Discard,
    Bless(usize),
    Buy(usize),
    Reroll,
    /// Leaves whoever is met in the room.
    Leave,
    Flee,
    Event(usize),
    Hire,
    Learn(usize),
    /// Pays the toll, or forces the way.
    Pay,
    Force,
    Drink,
    Donate,
    /// Pays the oracle.
    Reveal,
    /// Fights a plain monster by itself.
    Auto,
}

/// Why an action makes no sense now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    WrongPhase,
    BadChoice,
    SkillCooldown,
    NoPotion,
    HpFull,
    NoGold,
    SoldOut,
    PotionsFull,
    NoFlee,
    NoReroll,
    NoGear,
    StairsLocked,
    GateLocked,
    NoAuto,
    FountainDry,
}

impl Refusal {
    /// The name the texts of the bot know it by.
    pub const fn name(self) -> &'static str {
        match self {
            Self::WrongPhase => "wrong_phase",
            Self::BadChoice => "bad_choice",
            Self::SkillCooldown => "skill_cooldown",
            Self::NoPotion => "no_potion",
            Self::HpFull => "hp_full",
            Self::NoGold => "no_gold",
            Self::SoldOut => "sold_out",
            Self::PotionsFull => "potions_full",
            Self::NoFlee => "no_flee",
            Self::NoReroll => "no_reroll",
            Self::NoGear => "no_gear",
            Self::StairsLocked => "stairs_locked",
            Self::GateLocked => "gate_locked",
            Self::NoAuto => "no_auto",
            Self::FountainDry => "fountain_dry",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        text.write_str(self.name())
    }
}

/// The climb after an action.
pub struct Step {
    pub state: ClimbState,
    pub floor: i32,
    pub is_dead: bool,
}

/// What surrounds a climb: the settings of the day, for the oldest climbs
/// only, the creatures and the drawn floors.
#[derive(Clone, Copy)]
pub struct Surroundings<'a> {
    pub rules: &'a ClimbRules,
    pub foes: &'a FoePool,
    pub drawings: &'a [Floor],
}

/// Plays an action on the climb at `floor`, which stays untouched.
pub fn play(
    climb: &ClimbState,
    floor: i32,
    action: &Action,
    around: Surroundings<'_>,
) -> Result<Step, Refusal> {
    Play::on(climb.clone(), floor, around).act(action)
}
