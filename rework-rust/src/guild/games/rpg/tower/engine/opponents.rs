//! Who comes to fight, and how strong they are.
use super::{
    encounter::Encounter,
    play::Play,
    state::{Phase, RoomInfo},
};
use crate::{
    chance::{SeededRng, js_numbers::rounded},
    tower::{
        choices::{FoeRank, Heat, Mechanic, Trait},
        map::Room,
        numbers::{foes::foe_stats, stats::FourStats},
    },
};

/// From this level a plain monster may have a trait.
const TRAIT_LEVEL: i32 = 15;
const TRAIT_CHANCE: f64 = 0.2;

/// The shield of a guardian, as a share of its health.
const SHIELD: f64 = 0.35;
/// How much stronger the monsters are for who chose it.
pub const FEROCITY: f64 = 1.2;
/// What each cursed pact adds to the attack of the monsters.
const CURSE: f64 = 0.1;

pub(super) fn drawn_traits(rank: FoeRank, level: i32, luck: &mut SeededRng) -> Vec<Trait> {
    let is_plain = rank == FoeRank::Combat;
    if is_plain && !(level >= TRAIT_LEVEL && luck.happens(TRAIT_CHANCE)) {
        return Vec::new();
    }
    vec![luck.one_of(Trait::ALL)]
}

/// The strength set on a room.
#[derive(Clone, Copy)]
pub(super) struct Power {
    pub factor: f64,
    /// Whether the gold and the loot follow it.
    pub is_rewarded: bool,
}

impl Power {
    pub const PLAIN: Self = Self {
        factor: 1.0,
        is_rewarded: false,
    };

    pub fn of(room: &Room) -> Self {
        Self {
            factor: f64::from(room.power_percent) / 100.0,
            is_rewarded: room.power_reward,
        }
    }
}

/// Who is met, and what is already known of them.
pub(super) struct Opponent {
    pub rank: FoeRank,
    /// The creature the room asks for.
    pub name: Option<String>,
    pub info: Option<RoomInfo>,
    pub power: Power,
}

impl Opponent {
    pub const fn plain(rank: FoeRank) -> Self {
        Self {
            rank,
            name: None,
            info: None,
            power: Power::PLAIN,
        }
    }
}

const NEUTRAL: FourStats = FourStats {
    attack: 1.0,
    defense: 1.0,
    speed: 1.0,
    max_health: 1.0,
};

impl Play<'_> {
    /// Starts a fight at this level. Gives who is met, for the caller to add
    /// what is special about them.
    pub fn meet(&mut self, level: i32, opponent: Opponent) -> &mut Encounter {
        let rank = opponent.rank;
        let foes = self.around.foes;
        // A creature gone from the bestiary since is drawn as usual.
        let asked = opponent.name.and_then(|name| foes.by_name.get(&name));
        let foe = match asked {
            Some(foe) => foe.clone(),
            None => foes.drawn(rank, &mut self.luck),
        };
        let is_guardian = rank == FoeRank::Boss;
        let (traits, mechanic) = match opponent.info {
            Some(info) => (info.traits, info.mechanic.filter(|_| is_guardian)),
            None => {
                let traits = drawn_traits(rank, level, &mut self.luck);
                let mechanic = is_guardian.then(|| self.luck.one_of(Mechanic::ALL));
                (traits, mechanic)
            }
        };

        let plain = foe_stats(level, self.rules.floor_growth_percent, rank);
        let shape = foe.shape.unwrap_or(NEUTRAL);
        let power = opponent.power.factor;
        let ferocity = if self.has_heat(Heat::Ferocious) {
            FEROCITY
        } else {
            1.0
        };
        let cursed = 1.0 + CURSE * f64::from(self.state.curse);
        let mut times = FourStats {
            attack: shape.attack * power * ferocity * cursed,
            defense: shape.defense * power,
            speed: shape.speed,
            max_health: shape.max_health * power * ferocity,
        };
        for own in traits.iter().map(|own| own.multipliers()) {
            times.attack *= own.attack;
            times.defense *= own.defense;
            times.speed *= own.speed;
            times.max_health *= own.max_health;
        }
        let health = rounded(plain.max_health * times.max_health).max(1.0);
        let is_shielded = mechanic == Some(Mechanic::Shield);
        let is_plain = opponent.power.factor.to_bits() == 1.0_f64.to_bits();
        let bounty = if opponent.power.is_rewarded {
            power
        } else {
            1.0
        };
        let skills = self.state.skills.iter();
        self.state.phase = Phase::Combat;
        self.state.encounter.insert(Encounter {
            rank,
            name: foe.name,
            emoji: foe.emoji,
            health,
            max_health: health,
            attack: rounded(plain.attack * times.attack).max(1.0),
            defense: rounded(plain.defense * times.defense).max(0.0),
            speed: rounded(plain.speed * times.speed).max(1.0),
            cooldowns: skills.map(|skill| (skill.id.clone(), 0)).collect(),
            defense_multiplier: 1.0,
            evade: false,
            log: Vec::new(),
            turn: 0,
            is_charging: false,
            is_enraged: false,
            riposte: false,
            traits,
            mechanic,
            shield: if is_shielded {
                rounded(health * SHIELD)
            } else {
                0.0
            },
            minions: 0,
            is_phased: false,
            is_opened: false,
            last_stand_used: false,
            is_mimic: false,
            opens_exit: false,
            wanderer: None,
            is_ambush: false,
            captive: None,
            power: (!is_plain).then_some(power),
            bounty: (!is_plain).then_some(bounty),
        })
    }
}
