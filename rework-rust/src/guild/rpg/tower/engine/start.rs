//! The start of a climb.
use super::{
    notices::Notice,
    state::{ClimbState, Phase, Place},
};
use crate::{
    chance::SeededRng,
    tower::{
        choices::Heat,
        map::Floor,
        numbers::{
            blessings::Blessings, gear::GearSet, shards::MOST_FORTUNE, skills::TowerSkill,
            stats::CoreStats,
        },
        rules::ClimbRules,
    },
};

pub const MOST_POTIONS: i32 = 5;

/// What a climb starts with.
pub struct NewClimb {
    pub base: CoreStats,
    pub skills: Vec<TowerSkill>,
    /// The skills left behind, that a mentor may teach.
    pub skill_pool: Vec<TowerSkill>,
    pub heat: Vec<Heat>,
    pub potions: i32,
    pub gold: f64,
    pub fortune: f64,
    /// The floors come from this number.
    pub seed: i32,
    /// The fights and the loot, when they mustn't follow the floors.
    pub luck_seed: Option<i32>,
    pub rules: ClimbRules,
    /// The first floor, `None` for a climb of doors.
    pub floor: Option<Floor>,
}

pub fn new_climb(new: NewClimb) -> ClimbState {
    let mut luck = SeededRng::new(new.luck_seed.unwrap_or(new.seed));
    let map = new.floor.and_then(|floor| Place::first(floor, &mut luck));
    let potions = if new.heat.contains(&Heat::Dry) {
        0
    } else {
        Ord::min(MOST_POTIONS, new.potions)
    };
    let keys = map.iter().map(|place| place.layout.print()).collect();
    let mut state = ClimbState {
        v: 1,
        rng: luck.state,
        hp: new.base.max_health,
        base: new.base,
        gold: new.gold.trunc().max(0.0),
        potions,
        gear: GearSet::default(),
        blessings: Blessings::new(),
        skills: new.skills,
        phase: Phase::Doors,
        doors: Vec::new(),
        encounter: None,
        pending_loot: None,
        blessing_due: false,
        blessing_choices: Vec::new(),
        merchant: Vec::new(),
        shards: 0.0,
        floors_cleared: 0,
        kills: 0,
        boss_kills: 0,
        fortune: new.fortune.clamp(0.0, MOST_FORTUNE),
        floor_keys: Some(keys),
        notice: None::<Notice>,
        map,
        moves: Vec::new(),
        rules: None,
        merchant_rerolled: false,
        safe_leave: false,
        seed: new.seed,
        door_info: Vec::new(),
        event: None,
        curse: 0,
        trial: None,
        has_ally: false,
        fountain_pool: 0.0,
        fountain_delta: 0.0,
        skill_pool: new.skill_pool,
        mentor: Vec::new(),
        heat: new.heat,
        ghost_taken: None,
        burned: 0.0,
        weather: None,
    };
    match &mut state.map {
        Some(place) => {
            place.prepare(&mut luck);
            if place.entry_choices.is_empty() {
                state.moves = place.moves();
            } else {
                state.phase = Phase::Entry;
            }
        }
        None => state.set_doors(1, new.rules.boss_every, &mut luck),
    }
    state.rules = Some(new.rules);
    state.rng = luck.state;
    state
}
