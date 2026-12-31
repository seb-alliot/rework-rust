//! The village of a guild (`rpgGuildBuildings.ts`): what its buildings give to
//! every member.

/// The shares go from 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Perks {
    pub shop_discount: f64,
    pub forge_success: f64,
    pub more_xp: f64,
    pub more_coins: f64,
    pub attack: f64,
    pub defense: f64,
    pub max_health: f64,
}

/// The ceilings a server sets, as percentages.
#[derive(Clone, Copy, Debug)]
pub struct PerkCaps {
    pub shop_discount: i32,
    pub forge_success: i32,
    pub more_xp: i32,
    pub more_coins: i32,
}

/// What each building gives at its levels. A level replaces the one before.
const MARKET: [f64; 3] = [0.05, 0.10, 0.18];
const FORGE: [f64; 3] = [0.03, 0.07, 0.12];
const TAVERN: [f64; 3] = [0.05, 0.12, 0.22];
const VAULT: [f64; 3] = [0.06, 0.14, 0.25];
/// Attack and defense, then health.
const BARRACKS: [(f64, f64); 3] = [(3.0, 0.0), (7.0, 30.0), (14.0, 80.0)];

fn at<T: Copy>(levels: [T; 3], level: i32) -> Option<T> {
    let reached = usize::try_from(level).ok()?.checked_sub(1)?;
    levels.get(Ord::min(reached, 2)).copied()
}

/// The perks of a village, from its buildings and their levels.
pub fn perks_of<'a>(built: impl IntoIterator<Item = (&'a str, i32)>, caps: PerkCaps) -> Perks {
    let mut perks = Perks::default();
    let share = |levels, level| at(levels, level).unwrap_or(0.0);
    for (building, level) in built {
        match building {
            "market" => perks.shop_discount += share(MARKET, level),
            "forge" => perks.forge_success += share(FORGE, level),
            "tavern" => perks.more_xp += share(TAVERN, level),
            "vault" => perks.more_coins += share(VAULT, level),
            "barracks" => {
                let (strength, health) = at(BARRACKS, level).unwrap_or_default();
                perks.attack += strength;
                perks.defense += strength;
                perks.max_health += health;
            }
            _ => {}
        }
    }
    let under = |share: f64, cap: i32| share.min(f64::from(cap) / 100.0);
    Perks {
        shop_discount: under(perks.shop_discount, caps.shop_discount),
        forge_success: under(perks.forge_success, caps.forge_success),
        more_xp: under(perks.more_xp, caps.more_xp),
        more_coins: under(perks.more_coins, caps.more_coins),
        ..perks
    }
}
