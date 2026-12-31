//! Drinking a potion. Whatever refuses it does so before it leaves the bag: a module that
//! is off, a member without a clan or no raid under way would cost it for nothing.
use std::slice;

use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait},
};

use super::raid_assaults;
use crate::shops::Payers;
use base_database::data_server::data_server;
use base_discord::server_content::server;
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_profile::{ActiveModel, Model as Player},
};
use guild_progression::{
    clans::{
        contributions::source,
        member_points::{Award, award, clan_among},
        of_server,
    },
    levels::xp::{self, Given},
    players::{
        Character, Playing,
        bag::{Bag, Taken},
        slots::Wears,
    },
    refusals::{Refusal, Stopped},
    worth::Belongings,
};
use guild_rpg::chance::js_numbers::floor_i32;

const POTION: &str = "POTION";

/// What a potion did. The rewards are those really given, zero for the others.
pub struct Drunk {
    pub potion: Item,
    pub health: i32,
    pub energy: i32,
    pub level_xp: i32,
    pub clan_points: i64,
    pub assaults: i32,
}

/// Drinks one potion of the bag. `channel_id` is where a level it brings is announced.
pub async fn drink(
    player: &impl Playing,
    item_id: &str,
    channel_id: Option<&str>,
) -> Result<Drunk, Stopped> {
    let db = player.db();
    let known = player.player().await?;
    let owned = known.held(db, item_id).await?.quantity > 0;
    let potion = Items::find_by_id(item_id).one(db).await?;
    let Some(potion) = potion.filter(|_| owned) else {
        return Err(Refusal::of("rpg_inventory_item_gone", &[]).into());
    };
    let named = [("item", potion.name.as_str())];
    if !Payers::of(player).await?.pay_for(&potion) {
        return Err(Refusal::of("rpg_item_module_locked_desc", &named).into());
    }
    if potion.clan_points_reward > 0 && !is_in_clan(player).await? {
        return Err(Refusal::of("rpg_item_no_clan_desc", &named).into());
    }
    if potion.kind != POTION {
        return Err(Refusal::of("rpg_err_not_consumable", &[]).into());
    }
    // The ceiling is the one of the fights, gear included.
    let worth = Belongings::of(db, player.settings(), slice::from_ref(&known)).await?;
    let most_health = floor_i32(worth.statistics_of(&known).max_health);
    let most_energy = known.most_energy(player.settings());

    let transaction = db.begin().await?;
    let drinker = known.hold(&transaction).await?;
    let taken = drinker.take(&transaction, item_id, 1, Taken::Any).await?;
    if taken.is_none() {
        return Err(Refusal::of("rpg_err_potion_gone", &[]).into());
    }
    let (health, energy) =
        recover(&transaction, &drinker, &potion, (most_health, most_energy)).await?;
    let assaults = if potion.raid_assault_bonus > 0 {
        let (data_id, user_id) = (player.data_id(), player.user_id());
        raid_assaults::add(&transaction, data_id, user_id, potion.raid_assault_bonus).await?
    } else {
        0
    };
    transaction.commit().await?;

    // The potion is gone: what fails from here is logged, and holds nothing else back.
    let level_xp = give_xp(player, &potion, channel_id).await;
    let clan_points = give_clan_points(player, &potion).await;
    Ok(Drunk {
        potion,
        health,
        energy,
        level_xp,
        clan_points,
        assaults,
    })
}

async fn is_in_clan(player: &impl Playing) -> Result<bool, DbErr> {
    let (db, guild_id, user_id) = (player.db(), player.guild_id(), player.user_id());
    let clans = of_server(db, &data_server(db, guild_id).await).await?;
    Ok(match server::member(guild_id, user_id).await {
        Ok(member) => {
            let member = member.as_ref().as_ref();
            member.is_some_and(|member| clan_among(&clans, member).is_some())
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre illisible, potion de clan refusée");
            false
        }
    })
}

/// Gives back what the potion restores, up to `most` (health, then energy). Who is already
/// above keeps what they have.
async fn recover(
    transaction: &DatabaseTransaction,
    drinker: &Player,
    potion: &Item,
    (most_health, most_energy): (i32, i32),
) -> Result<(i32, i32), DbErr> {
    let healed = drinker.health.saturating_add(potion.hp_restore);
    let rested = Ord::max(0, drinker.energy).saturating_add(potion.energy_restore);
    let health = Ord::max(drinker.health, Ord::min(most_health, healed));
    let energy = Ord::max(drinker.energy, Ord::min(most_energy, rested));
    let row = ActiveModel {
        id: Unchanged(drinker.id.clone()),
        health: Set(health),
        energy: Set(energy),
        ..Default::default()
    };
    row.update(transaction).await?;
    Ok((health, energy))
}

async fn give_xp(player: &impl Playing, potion: &Item, channel_id: Option<&str>) -> i32 {
    let amount = potion.level_xp_reward;
    if amount <= 0 {
        return 0;
    }
    let (guild_id, user_id) = (player.guild_id(), player.user_id());
    let given = Given {
        channel_id,
        ..Given::default()
    };
    match xp::give(player.engine(), guild_id, user_id, i64::from(amount), given).await {
        Ok(Some(_)) => amount,
        Ok(None) => 0,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "XP d'une potion non versée");
            0
        }
    }
}

async fn give_clan_points(player: &impl Playing, potion: &Item) -> i64 {
    if potion.clan_points_reward <= 0 {
        return 0;
    }
    let (guild_id, user_id) = (player.guild_id(), player.user_id());
    let awards = [Award {
        user_id: user_id.to_string(),
        amount: i64::from(potion.clan_points_reward),
    }];
    let engine = player.engine();
    match award(engine, guild_id, source::RPG_ITEM, &awards, None).await {
        Ok(granted) => granted.get(user_id).copied().unwrap_or(0),
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "points de clan d'une potion non versés");
            0
        }
    }
}
