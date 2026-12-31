//! Paying with shards. The row of the climber is held from the checks to the payment.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait},
};

use super::{bought_in, has, payable::can_be_paid, period_of, price_of};
use crate::{
    formulaires::towers::tower_settings::Upgrade,
    tower::{
        climbs::{Climbing, PlayedTower, day_of, upgrade_levels},
        prizes::{StatGain, pay},
    },
};
use entities_games::{
    rpg_tower_profile as climber,
    rpg_tower_reward::{self as reward, Model as Reward},
};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

fn refused(text: &'static str) -> Stopped {
    Refusal::of(text, &[]).into()
}

/// The price leaves out the `{emoji}` of the currency, which the screen knows.
fn too_dear(price: i64, climber: &climber::Model) -> Stopped {
    let values = [("price", price), ("balance", climber.shards.into())];
    Refusal::counting("tower_refused_shards", &values).into()
}

/// The tower of the server while it is open: a button may be older than its closing.
// Bot: only the start of a climb read it.
async fn open_tower(player: &impl Playing) -> Result<PlayedTower, Stopped> {
    let tower = PlayedTower::of_server(player.db(), player.guild_id()).await?;
    if tower.is_open(player.settings()) {
        Ok(tower)
    } else {
        Err(refused("tower_refused_disabled"))
    }
}

/// Holds the row of the climber until the purchase is written: two clicks on the last one
/// only buy one.
async fn hold(
    transaction: &DatabaseTransaction,
    climber: &climber::Model,
) -> Result<climber::Model, DbErr> {
    climber::Entity::find_by_id(climber.id.as_str())
        .lock_exclusive()
        .one(transaction)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_tower_profiles {}", climber.id)))
}

/// Buys a reward of the shop and pays it to the character. Gives it back with the statistic
/// it added, which the player can't know before when it is drawn.
pub async fn buy_reward(
    player: &impl Playing,
    reward_id: &str,
) -> Result<(Reward, Option<StatGain>), Stopped> {
    let db = player.db();
    open_tower(player).await?;
    let reward = search!(reward::Entity =>
        Id eq reward_id, GuildId eq player.data_id(), Kind eq "SHOP", Enabled eq true)
    .first(db)
    .await?;
    let reward = reward.ok_or_else(|| refused("tower_refused_unavailable"))?;
    if !can_be_paid(player, &reward).await? {
        return Err(refused("tower_refused_unavailable"));
    }
    let period = period_of(&reward, day_of(db, player.guild_id()).await?);
    let climber = player.climber().await?;

    let transaction = db.begin().await?;
    let held = hold(&transaction, &climber).await?;
    if !reward.repeatable && has(&held, &reward) {
        return Err(refused("tower_refused_owned"));
    }
    let bought = bought_in(&period, &held.purchases, &reward.id);
    if reward.max_purchases > 0 && bought >= i64::from(reward.max_purchases) {
        let text = match reward.limit_period.as_str() {
            "DAILY" => "tower_refused_limit_daily",
            "WEEKLY" => "tower_refused_limit_weekly",
            _ => "tower_refused_limit",
        };
        let most = [("max", i64::from(reward.max_purchases))];
        return Err(Refusal::counting(text, &most).into());
    }
    if held.shards < reward.price {
        return Err(too_dear(reward.price.into(), &held));
    }
    let count = json!({ "count": bought + 1, "key": period });
    let mut row = climber::ActiveModel {
        id: Unchanged(held.id),
        shards: Set(held.shards - reward.price),
        purchases: Set(with(held.purchases, &reward.id, count)),
        ..<climber::ActiveModel as Default>::default()
    };
    if !reward.repeatable {
        let mut claimed = held.claimed_reward_ids.unwrap_or_default();
        claimed.push(reward.id.clone());
        row.claimed_reward_ids = Set(Some(claimed));
    }
    row.update(&transaction).await?;
    transaction.commit().await?;

    let reason = format!("Tour : achat de {}", reward.name);
    let gain = pay(player, &reward, &reason).await;
    Ok((reward, gain))
}

/// `kept` with `value` under `name`; what else is there stays.
fn with(kept: Value, name: &str, value: Value) -> Value {
    let mut kept = match kept {
        Value::Object(kept) => kept,
        _ => Map::new(),
    };
    kept.insert(name.to_string(), value);
    Value::Object(kept)
}

/// Buys the next level of an upgrade, and gives that level. The levels of the upgrades a
/// server took away stay: bringing one back gives them again.
pub async fn buy_upgrade(player: &impl Playing, id: &str) -> Result<(Upgrade, i32), Stopped> {
    let tower = open_tower(player).await?;
    let mut upgrades = tower.rules().upgrades.into_iter();
    let upgrade = upgrades.find(|upgrade| upgrade.id == id && upgrade.enabled);
    let upgrade = upgrade.ok_or_else(|| refused("tower_refused_unavailable"))?;
    let climber = player.climber().await?;

    let transaction = player.db().begin().await?;
    let held = hold(&transaction, &climber).await?;
    let levels = upgrade_levels(&held.upgrades, std::slice::from_ref(&upgrade));
    let level = levels.get(&upgrade.id).copied().unwrap_or(0);
    if level >= upgrade.max_level {
        return Err(refused("tower_refused_upgrade_max"));
    }
    let price = price_of(&upgrade, level);
    if f64::from(held.shards) < price {
        return Err(too_dear(price as i64, &held));
    }
    let row = climber::ActiveModel {
        id: Unchanged(held.id),
        // Whole, and no more than what they have.
        shards: Set(held.shards - price as i32),
        upgrades: Set(with(held.upgrades, &upgrade.id, json!(level + 1))),
        ..<climber::ActiveModel as Default>::default()
    };
    row.update(&transaction).await?;
    transaction.commit().await?;
    Ok((upgrade, level + 1))
}
