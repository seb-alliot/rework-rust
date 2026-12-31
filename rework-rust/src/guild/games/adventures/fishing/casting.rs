//! One cast of the line.
use runique::{
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};
use sea_query::ExprTrait;

use super::{Angler, REST, Waters};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    rpg_fish::Model as OwnFish,
    rpg_fish_catch::{ActiveModel, Entity as Catches},
    rpg_profile::{Column, Entity},
};
use guild_economy::fishing::fish::{RARITIES, ShownFish, species};
use guild_progression::{characters, players::Playing, purses::Purse, refusals::Stopped};
use guild_rpg::chance::SeededRng;

const ENERGY: i32 = 5;
/// The rule that weighs each of [`RARITIES`].
const WEIGHTS: [&str; RARITIES.len()] = [
    "fishWeightCommon",
    "fishWeightUncommon",
    "fishWeightRare",
    "fishWeightEpic",
    "fishWeightLegendary",
];

pub struct Catch {
    pub name: String,
    pub emoji: String,
    pub rarity: String,
    pub value: i32,
    pub xp: i32,
    pub is_new_species: bool,
    /// All they ever caught, this one included.
    pub total: i32,
    pub next_at: NaiveDateTime,
}

pub enum Cast {
    Caught(Catch),
    /// Until when.
    Waiting(NaiveDateTime),
    Exhausted,
    /// The server switched every species off.
    NoFish,
}

pub async fn cast(player: &impl Playing) -> Result<Cast, Stopped> {
    player.opened()?;
    let angler = player.player().await?;
    if let Some(again) = angler.casts_again_at() {
        return Ok(Cast::Waiting(again));
    }
    if angler.energy < ENERGY {
        return Ok(Cast::Exhausted);
    }
    let own = player.own_fish().await?;
    let Some(fish) = drawn(player, &own) else {
        return Ok(Cast::NoFish);
    };

    // Bot: only the energy was asked again as it was written, so two clicks at once caught
    // two fish within the same wait.
    let (db, at) = (player.db(), now());
    let transaction = db.begin().await?;
    let paid = Entity::update_many()
        .col_expr(Column::Balance, Expr::col(Column::Balance).add(fish.value))
        .col_expr(Column::Xp, Expr::col(Column::Xp).add(fish.xp))
        .col_expr(Column::Energy, Expr::col(Column::Energy).sub(ENERGY))
        .col_expr(
            Column::TotalFishCaught,
            Expr::col(Column::TotalFishCaught).add(1),
        )
        .col_expr(Column::LastFish, Expr::value(at))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::Id.eq(angler.id.as_str()))
        .filter(Column::Energy.gte(ENERGY))
        .filter(
            Condition::any()
                .add(Column::LastFish.is_null())
                .add(Column::LastFish.lte(at - REST)),
        )
        .exec_with_returning(&transaction)
        .await?;
    let Some(angler) = paid.into_iter().next() else {
        drop(transaction);
        let again = player.player().await?.casts_again_at();
        return Ok(again.map_or(Cast::Exhausted, Cast::Waiting));
    };
    // Asked before the catch is written: it would count as the first one.
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let known = search!(Catches =>
        GuildId eq data_id, UserId eq user_id, FishName eq fish.name)
    .into_select()
    .one(&transaction)
    .await?;
    let caught = ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        fish_name: Set(fish.name.to_string()),
        fish_emoji: Set(fish.emoji.to_string()),
        rarity: Set(fish.rarity.to_string()),
        value: Set(fish.value),
        ..Default::default()
    };
    caught.insert(&transaction).await?;
    characters::climb(&transaction, data_id, user_id).await?;
    transaction.commit().await?;

    let (coins, is_new_species) = (i64::from(fish.value), known.is_none());
    player.count_coins(coins).await;
    let told = BusinessEvent::RpgFishCaught {
        user_id: user_id.to_string(),
        fish_name: fish.name.to_string(),
        rarity: fish.rarity.to_string(),
        coins,
        xp: i64::from(fish.xp),
        new_species: is_new_species,
    };
    announce(player.guild_id(), &told);
    Ok(Cast::Caught(Catch {
        name: fish.name.to_string(),
        emoji: fish.emoji.to_string(),
        rarity: fish.rarity.to_string(),
        value: fish.value,
        xp: fish.xp,
        is_new_species,
        total: angler.total_fish_caught,
        next_at: at + REST,
    }))
}

/// A rarity first, by the weights of the server, then one of its species: ten more common
/// fish don't make the legendary ones rarer.
fn drawn<'a>(player: &impl Playing, own: &'a [OwnFish]) -> Option<ShownFish<'a>> {
    let mut swimming = species(own, &HashMap::new());
    swimming.retain(|fish| fish.enabled);
    let mut weights = WEIGHTS.map(|rule| player.rule(rule));
    if weights.iter().all(|weight| *weight == 0) {
        weights = RARITIES.map(|(_, usual)| i32::from(usual));
    }
    let rarities = RARITIES.iter().zip(weights);
    let weights: Vec<(&str, f64)> = rarities
        .map(|((rarity, _), weight)| (*rarity, f64::from(weight)))
        .filter(|(rarity, weight)| {
            *weight > 0.0 && swimming.iter().any(|fish| fish.rarity == *rarity)
        })
        .collect();
    let mut luck = SeededRng::unguessable();
    let rarity = luck.weighted(&weights)?;
    swimming.retain(|fish| fish.rarity == rarity);
    let at = luck.below(swimming.len());
    (at < swimming.len()).then(|| swimming.swap_remove(at))
}
