//! What the Tower gives to a character: a milestone, or something bought there.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use base_writing::sent_values::Filled;
use entities_games::{
    rpg_profile::{ActiveModel, Model as Player},
    rpg_tower_reward::Model as Reward,
};
use guild_progression::{
    characters,
    clans::contributions::source::RPG_TOWER,
    coins,
    players::{
        Character, Playing, bag::Bag, rewards::Rewarded, slots::MOST_BONUS_ENERGY, titles::Titles,
    },
    quests::teams,
    role_gifts,
};
use guild_rpg::chance::SeededRng;

/// The health a point is worth, as when a player spends one.
const HEALTH_PER_POINT: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    /// To spend as they like.
    Points,
    Attack,
    Defense,
    Speed,
    Health,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatGain {
    pub stat: Stat,
    pub amount: i32,
}

/// What `points` of a statistic of a reward add; `roll`, below 1, chooses the one of
/// `RANDOM`.
pub fn stat_gain(stat: Option<&str>, points: i32, roll: f64) -> Option<StatGain> {
    const DRAWN: [Stat; 4] = [Stat::Attack, Stat::Defense, Stat::Speed, Stat::Health];
    if points <= 0 {
        return None;
    }
    let stat = match stat? {
        "POINTS" => Stat::Points,
        "ATTACK" => Stat::Attack,
        "DEFENSE" => Stat::Defense,
        "SPEED" => Stat::Speed,
        "HEALTH" => Stat::Health,
        "RANDOM" => {
            let place = (roll.max(0.0) * DRAWN.len() as f64) as usize;
            DRAWN[place.min(DRAWN.len() - 1)]
        }
        _ => return None,
    };
    let worth = if stat == Stat::Health {
        HEALTH_PER_POINT
    } else {
        1
    };
    Some(StatGain {
        stat,
        amount: points.saturating_mul(worth),
    })
}

/// Pays a reward, once whatever earned it is written. Each part stands alone: a role
/// Discord refuses doesn't keep the rest, which can't be asked for again. Gives the
/// statistic received, for the shop to tell which one was drawn.
pub async fn pay(player: &impl Playing, reward: &Reward, reason: &str) -> Option<StatGain> {
    let roll = SeededRng::unguessable().draw();
    let gain = stat_gain(reward.stat.as_deref(), reward.stat_amount, roll);
    let paid = match pay_character(player, reward, gain).await {
        Ok(()) => gain,
        Err(error) => {
            not_paid(
                player,
                reward,
                "pièces, XP, statistiques, énergie, bons et objet",
                &error,
            );
            None
        }
    };
    if let Some(title_id) = &reward.title_id {
        let given = async {
            let character = player.player().await?;
            character.grant(player.db(), title_id).await
        };
        if let Err(error) = given.await {
            not_paid(player, reward, "titre", &error);
        }
    }
    let (engine, guild_id, user_id) = (player.engine(), player.guild_id(), player.user_id());
    let points = i64::from(reward.clan_points);
    teams::award(engine, guild_id, user_id, points, RPG_TOWER).await;
    if let Some(role_id) = &reward.role_id
        && let Err(error) = give_role(player, role_id, reason).await
    {
        not_paid(player, reward, "rôle", &error);
    }
    paid
}

fn not_paid(player: &impl Playing, reward: &Reward, what: &str, error: &dyn std::fmt::Display) {
    let (guild_id, user_id) = (player.guild_id(), player.user_id());
    tracing::warn!(%error, guild_id, user_id, reward = %reward.name, what, "récompense de la Tour non versée");
}

/// All that is written on the character, at once.
async fn pay_character(
    player: &impl Playing,
    reward: &Reward,
    gain: Option<StatGain>,
) -> Result<(), DbErr> {
    let has_numbers = reward.coins > 0 || reward.xp > 0 || gain.is_some();
    let has_more = reward.max_energy > 0 || reward.reclass_vouchers > 0;
    let item_name = reward.item_name.filled();
    if !has_numbers && !has_more && item_name.is_none() {
        return Ok(());
    }
    let item = match item_name {
        Some(name) => player.item_named(name).await?,
        None => None,
    };
    if item.is_none()
        && let Some(name) = item_name
    {
        let guild_id = player.guild_id();
        tracing::warn!(guild_id, name, reward = %reward.id, "objet d'une récompense de la Tour introuvable");
    }
    let character = player.player().await?;
    let transaction = player.db().begin().await?;
    let held = character.hold(&transaction).await?;
    if gain.is_some() || has_more {
        let changed = improved(&held, reward, gain);
        changed.update(&transaction).await?;
    }
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let (coins, xp) = (reward.coins.into(), reward.xp.into());
    if xp > 0 {
        characters::earn(&transaction, data_id, user_id, coins, xp).await?;
    } else {
        coins::give(&transaction, data_id, user_id, coins).await?;
    }
    if let Some(item) = item {
        held.put(&transaction, &item.id, 1).await?;
    }
    transaction.commit().await
}

/// More full health heals as much, and more energy fills as much: neither would show before
/// the next rest.
fn improved(held: &Player, reward: &Reward, gain: Option<StatGain>) -> ActiveModel {
    let mut row = ActiveModel {
        id: Unchanged(held.id.clone()),
        ..<ActiveModel as Default>::default()
    };
    if reward.reclass_vouchers > 0 {
        let vouchers = held
            .reclass_vouchers
            .saturating_add(reward.reclass_vouchers);
        row.reclass_vouchers = Set(vouchers);
    }
    let room = Ord::max(0, MOST_BONUS_ENERGY - held.bonus_max_energy);
    let energy = Ord::min(reward.max_energy, room);
    if energy > 0 {
        row.bonus_max_energy = Set(held.bonus_max_energy + energy);
        row.energy = Set(held.energy.saturating_add(energy));
    }
    if let Some(StatGain { stat, amount }) = gain {
        let more = |now: i32| Set(now.saturating_add(amount));
        match stat {
            Stat::Points => row.stat_points = more(held.stat_points),
            Stat::Attack => row.attack = more(held.attack),
            Stat::Defense => row.defense = more(held.defense),
            Stat::Speed => row.speed = more(held.speed),
            Stat::Health => {
                row.max_health = more(held.max_health);
                row.health = more(held.health);
            }
        }
    }
    row
}

/// On the server the player is on; inside a network, else on the one that keeps the
/// rewards, whose roles they name.
async fn give_role(
    player: &impl Playing,
    role_id: &str,
    reason: &str,
) -> Result<(), role_gifts::NotGiven> {
    let (db, user_id) = (player.db(), player.user_id());
    let (guild_id, data_id) = (player.guild_id(), player.data_id());
    let is_given = role_gifts::give(db, guild_id, user_id, role_id, None, reason).await;
    if data_id != guild_id && !matches!(is_given, Ok(true)) {
        role_gifts::give(db, data_id, user_id, role_id, None, reason).await?;
        return Ok(());
    }
    is_given.map(|_| ())
}
