//! What a beaten monster leaves (`rollMonsterLoot` in `rpgDuel.ts`).
use crate::formulaires::{DroppedItem, drops_in};
use entities_games::rpg_monster::Model;
use guild_rpg::chance::SeededRng;

/// The most the luck adds to the rewards of a monster.
const LUCK_SHARE: f64 = 0.3;

pub struct Loot {
    pub xp: i64,
    pub coins: i64,
    /// One item at most, the first of the list to be drawn.
    pub drop: Option<DroppedItem>,
}

/// A beaten monster, of a hunt, a boss fight or a dungeon.
pub trait Lootable {
    fn loot(&self, luck: &mut SeededRng) -> Loot;
}

impl Lootable for Model {
    fn loot(&self, luck: &mut SeededRng) -> Loot {
        let xp = raised(self.xp_reward, luck);
        let coins = raised(self.coin_reward, luck);
        let drop = drops_in(&self.drops)
            .into_iter()
            .find(|drop| luck.happens(drop.chance));
        Loot {
            xp,
            coins: coins + drop.as_ref().map_or(0, |drop| drop.coin_bonus),
            drop,
        }
    }
}

fn raised(reward: i32, luck: &mut SeededRng) -> i64 {
    let most = (f64::from(reward) * LUCK_SHARE).floor();
    i64::from(reward) + (luck.draw() * most).floor() as i64
}
