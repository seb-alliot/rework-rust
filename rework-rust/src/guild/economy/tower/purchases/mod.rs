//! What the shards buy: the rewards a server sells, and the upgrades of the Tower
//! (`getTowerShop`, `buyTowerReward` and `buyTowerUpgrade` of `rpgTowerService.ts`).
mod buying;
mod payable;

use runique::{
    chrono::{Datelike, Days},
    prelude::{serde_json::Value, *},
};

pub use self::buying::{buy_reward, buy_upgrade};
use super::climbs::{Climbing, Milestone, PlayedTower, day_of, upgrade_levels};
use crate::formulaires::towers::tower_settings::Upgrade;
use entities_games::{
    rpg_tower_profile as climber,
    rpg_tower_reward::{self as reward, Model as Reward},
};
use guild_progression::players::Playing;
use guild_rpg::tower::numbers::shards::upgrade_price;

/// The milestones to come that are shown.
const MILESTONES_SHOWN: usize = 3;

/// An upgrade on sale, the level the player has of it and the price of the next one.
pub struct OnSale {
    pub upgrade: Upgrade,
    pub level: i32,
    pub price: f64,
}

/// A reward on sale, and what the player has bought of it in its period.
pub struct Article {
    pub sold: Milestone,
    pub bought: i64,
    /// It is sold once, and they have it.
    pub is_owned: bool,
}

/// The shop as a player finds it.
pub struct Shop {
    pub climber: climber::Model,
    pub upgrades: Vec<OnSale>,
    pub articles: Vec<Article>,
    /// The next milestones they will reach.
    pub milestones: Vec<Milestone>,
}

fn price_of(upgrade: &Upgrade, level: i32) -> f64 {
    upgrade_price(upgrade.base_cost, upgrade.cost_growth_percent, level)
}

fn has(climber: &climber::Model, reward: &Reward) -> bool {
    let claimed = climber.claimed_reward_ids.as_deref().unwrap_or_default();
    claimed.contains(&reward.id)
}

/// What a limit is counted over: the day, the Monday of the week, or nothing for a limit
/// that never starts again.
fn period_of(reward: &Reward, day: NaiveDate) -> String {
    match reward.limit_period.as_str() {
        "DAILY" => day.to_string(),
        "WEEKLY" => {
            let since_monday = day.weekday().num_days_from_monday();
            (day - Days::new(since_monday.into())).to_string()
        }
        _ => String::new(),
    }
}

/// How many were bought in `period`. The first counters were plain numbers, which count
/// for ever.
fn bought_in(period: &str, purchases: &Value, reward_id: &str) -> i64 {
    let Some(kept) = purchases.get(reward_id) else {
        return 0;
    };
    let (count, counted_over) = if kept.is_number() {
        (kept, "")
    } else {
        (&kept["count"], kept["key"].as_str().unwrap_or_default())
    };
    let count = count.as_i64().filter(|count| *count > 0);
    count.filter(|_| counted_over == period).unwrap_or(0)
}

impl Shop {
    pub async fn of(player: &impl Playing, tower: &PlayedTower) -> Result<Self, DbErr> {
        let (db, data_id) = (player.db(), player.data_id());
        let sold = search!(reward::Entity =>
            GuildId eq data_id, Kind eq "SHOP", Enabled eq true, asc Price, asc Name);
        let milestones = search!(reward::Entity =>
            GuildId eq data_id, Kind eq "MILESTONE", Enabled eq true, asc Floor);
        let (climber, sold, milestones, day) = tokio::try_join!(
            player.climber(),
            sold.all(db),
            milestones.all(db),
            day_of(db, player.guild_id()),
        )?;
        let to_come = milestones
            .into_iter()
            .filter(|reward| !has(&climber, reward));
        let to_come = to_come.take(MILESTONES_SHOWN).collect();
        let (sold, milestones) =
            tokio::join!(Milestone::named(db, sold), Milestone::named(db, to_come));

        let upgrades = tower.rules().upgrades;
        let levels = upgrade_levels(&climber.upgrades, &upgrades);
        let upgrades = upgrades.into_iter().filter(|upgrade| upgrade.enabled);
        let upgrades = upgrades.map(|upgrade| {
            let level = levels.get(&upgrade.id).copied().unwrap_or(0);
            OnSale {
                price: price_of(&upgrade, level),
                level,
                upgrade,
            }
        });
        let articles = sold.into_iter().map(|sold| {
            let reward = &sold.reward;
            let period = period_of(reward, day);
            Article {
                bought: bought_in(&period, &climber.purchases, &reward.id),
                is_owned: !reward.repeatable && has(&climber, reward),
                sold,
            }
        });
        Ok(Self {
            upgrades: upgrades.collect(),
            articles: articles.collect(),
            milestones,
            climber,
        })
    }
}
