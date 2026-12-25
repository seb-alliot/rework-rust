//! What the monsters leave, scaled with their difficulty.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::Condition;

use crate::{
    formulaires::drops_in,
    game_settings::difficulty_scale::{COINS, DROP_CHANCE, Move, rounded},
    rewards::reward_checks::items_of,
};
use entities_games::{rpg_item as item, rpg_monster::Model};

/// A drop never disappears, and never hides those after it: a victory draws a
/// single one, in their order.
const LEAST_CHANCE: f64 = 0.01;

const BEST_CHANCE: f64 = 0.95;

/// The names of the items giving something in another module: a drop only
/// names its item.
pub(super) async fn names_giving_elsewhere(
    db: &ADb,
    data_id: &str,
) -> Result<HashSet<String>, DbErr> {
    let names: Vec<String> = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(items_of(data_id))
        .filter(
            Condition::any()
                .add(item::Column::LevelXpReward.gt(0))
                .add(item::Column::ClanPointsReward.gt(0)),
        )
        .into_tuple()
        .all(db)
        .await?;
    Ok(names.into_iter().collect())
}

/// The drops of a monster at the new difficulty.
pub(super) struct Rescaled {
    pub(super) drops: Vec<Value>,
    pub(super) is_changed: bool,
    /// Those left as they were for what they give in another module.
    pub(super) kept: usize,
}

pub(super) fn rescaled_drops(
    monster: &Model,
    giving_elsewhere: &HashSet<String>,
    difficulty: Move<'_>,
) -> Rescaled {
    let mut rescaled = Rescaled {
        drops: drops_in(&monster.drops),
        is_changed: false,
        kept: 0,
    };
    let chance_ratio = difficulty.ratio(DROP_CHANCE, monster.level);
    let coin_ratio = difficulty.ratio(COINS, monster.level);
    for drop in &mut rescaled.drops {
        let name = drop["itemName"].as_str().unwrap_or_default();
        if giving_elsewhere.contains(name) {
            rescaled.kept += 1;
            continue;
        }
        let (chance, coins) = (
            drop["chance"].as_f64().unwrap_or(0.0),
            drop["coinBonus"].as_i64().unwrap_or(0),
        );
        // A certain drop was written by hand: it may stay certain.
        let best = if chance >= 1.0 { 1.0 } else { BEST_CHANCE };
        let new_chance = rounded(chance * chance_ratio * 1000.0) / 1000.0;
        let new_chance = new_chance.max(LEAST_CHANCE).min(best);
        let new_coins = rounded(coins as f64 * coin_ratio).max(0.0) as i64;
        if new_chance != chance || new_coins != coins {
            rescaled.is_changed = true;
            drop["chance"] = json!(new_chance);
            drop["coinBonus"] = json!(new_coins);
        }
    }
    rescaled
}
