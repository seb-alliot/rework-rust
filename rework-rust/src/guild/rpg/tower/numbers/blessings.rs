//! The blessings gathered during a climb. Their ranks add up.
use std::collections::BTreeMap;

use crate::chance::SeededRng;

/// The rank of each blessing received, by its name.
pub type Blessings = BTreeMap<String, i32>;

/// What a blessing gives. The shares go from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct BlessingEffect {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
    pub critical: f64,
    pub lifesteal: f64,
    pub thorns: f64,
    pub damage_reduction: f64,
    pub armor_piercing: f64,
    pub heal_after_fight: f64,
    pub gold: f64,
    pub shorter_wait: i32,
}

impl BlessingEffect {
    const NONE: Self = Self {
        attack: 0.0,
        defense: 0.0,
        speed: 0.0,
        max_health: 0.0,
        critical: 0.0,
        lifesteal: 0.0,
        thorns: 0.0,
        damage_reduction: 0.0,
        armor_piercing: 0.0,
        heal_after_fight: 0.0,
        gold: 0.0,
        shorter_wait: 0,
    };

    /// Everything the blessings received give.
    pub(super) fn of_all(blessings: &Blessings) -> Self {
        let mut sum = Self::NONE;
        for (id, rank) in blessings {
            let Some(blessing) = blessing(id).filter(|_| *rank > 0) else {
                continue;
            };
            let rank = Ord::min(*rank, blessing.max_rank);
            let (each, times) = (&blessing.per_rank, f64::from(rank));
            sum.attack += each.attack * times;
            sum.defense += each.defense * times;
            sum.speed += each.speed * times;
            sum.max_health += each.max_health * times;
            sum.critical += each.critical * times;
            sum.lifesteal += each.lifesteal * times;
            sum.thorns += each.thorns * times;
            sum.damage_reduction += each.damage_reduction * times;
            sum.armor_piercing += each.armor_piercing * times;
            sum.heal_after_fight += each.heal_after_fight * times;
            sum.gold += each.gold * times;
            sum.shorter_wait += each.shorter_wait * rank;
        }
        sum
    }
}

pub struct Blessing {
    pub id: &'static str,
    /// The icon of the bot it is drawn with.
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub max_rank: i32,
    /// What one rank gives.
    pub per_rank: BlessingEffect,
}

const fn blessing_of(
    [id, icon, name, description]: [&'static str; 4],
    max_rank: i32,
    per_rank: BlessingEffect,
) -> Blessing {
    Blessing {
        id,
        icon,
        name,
        description,
        max_rank,
        per_rank,
    }
}

const NONE: BlessingEffect = BlessingEffect::NONE;

#[rustfmt::skip]
pub static BLESSINGS: [Blessing; 12] = [
    blessing_of(["might", "rpgAtk", "Puissance", "+12 % d'attaque par rang"], 3, BlessingEffect { attack: 0.12, ..NONE }),
    blessing_of(["bulwark", "rpgDef", "Rempart", "+12 % de défense par rang"], 3, BlessingEffect { defense: 0.12, ..NONE }),
    blessing_of(["vitality", "rpgHp", "Vitalité", "+15 % de PV max par rang"], 3, BlessingEffect { max_health: 0.15, ..NONE }),
    blessing_of(["swift", "rpgSpd", "Célérité", "+12 % de vitesse par rang"], 3, BlessingEffect { speed: 0.12, ..NONE }),
    blessing_of(["keen", "rpgCrit", "Œil vif", "+5 % de coups critiques par rang"], 3, BlessingEffect { critical: 0.05, ..NONE }),
    blessing_of(["leech", "rpgPotion", "Sangsue", "+5 % de vol de vie par rang"], 3, BlessingEffect { lifesteal: 0.05, ..NONE }),
    blessing_of(["thorns", "shield", "Ronces", "+10 % de dégâts renvoyés par rang"], 3, BlessingEffect { thorns: 0.1, ..NONE }),
    blessing_of(["stoneskin", "rpgArmor", "Peau de pierre", "-5 % de dégâts subis par rang"], 3, BlessingEffect { damage_reduction: 0.05, ..NONE }),
    blessing_of(["piercing", "rpgSword", "Perce-armure", "+10 % de défense ignorée par rang"], 3, BlessingEffect { armor_piercing: 0.1, ..NONE }),
    blessing_of(["second_wind", "rpgRest", "Second souffle", "Rend 8 % des PV après chaque victoire, par rang"], 3, BlessingEffect { heal_after_fight: 0.08, ..NONE }),
    blessing_of(["greed", "coins", "Avarice", "+25 % d'or par rang"], 2, BlessingEffect { gold: 0.25, ..NONE }),
    blessing_of(["focus", "rpgEnergy", "Concentration", "Recharge des compétences réduite d'un tour"], 1, BlessingEffect { shorter_wait: 1, ..NONE }),
];

pub fn blessing(id: &str) -> Option<&'static Blessing> {
    BLESSINGS.iter().find(|blessing| blessing.id == id)
}

/// Three blessings to choose from: never one at its highest rank, nor a new
/// one once there are `most` of them.
pub fn offered(received: &Blessings, most: i32, luck: &mut SeededRng) -> Vec<String> {
    let rank = |id: &str| received.get(id).copied().unwrap_or(0);
    let kinds = received.values().filter(|rank| **rank > 0).count();
    let is_full = i32::try_from(kinds).is_ok_and(|kinds| kinds >= most);
    let mut left: Vec<&str> = BLESSINGS
        .iter()
        .filter(|blessing| rank(blessing.id) < blessing.max_rank)
        .filter(|blessing| !is_full || rank(blessing.id) > 0)
        .map(|blessing| blessing.id)
        .collect();
    let mut choices = Vec::with_capacity(3);
    while choices.len() < 3 && !left.is_empty() {
        choices.push(left.remove(luck.below(left.len())).to_string());
    }
    choices
}
