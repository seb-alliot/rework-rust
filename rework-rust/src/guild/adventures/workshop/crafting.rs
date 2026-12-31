//! Crafting an item: its materials and its coins against one copy of it.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::recipes::Recipes;
use crate::{bag_uses::contents, catalog::loots::Loots, fights::creatures::Prey};
use entities_games::{
    rpg_battle::{Column as Battle, Entity as Battles},
    rpg_item::Model as Item,
    rpg_profile::Model as Player,
    rpg_recipe::Model as Recipe,
};
use guild_economy::{formulaires::Ingredient, objects::recipes::ingredients};
use guild_progression::{
    daily_gains::{self, Gained},
    objectives::Objectives,
    players::{Playing, bag::Bag},
    purses::purchases::Purchase,
    quests::Objective,
    refusals::{Refusal, Stopped},
};

/// A material, and how many of it the player has.
pub struct Material {
    pub name: String,
    pub asked: i64,
    pub owned: i64,
}

impl Material {
    pub const fn is_missing(&self) -> bool {
        self.owned < self.asked
    }
}

/// A recipe, as one player stands before it.
pub struct Craftable {
    pub recipe: Recipe,
    pub made: Item,
    pub materials: Vec<Material>,
    /// Whether they have the level, the coins and the materials.
    pub is_ready: bool,
}

/// How many of the items of this name a bag holds: a server may have written its own beside
/// the shipped one, and both are the same material.
pub fn owned_named(bag: &[(Item, i32)], name: &str) -> i64 {
    let named = bag.iter().filter(|(item, _)| item.name == name);
    named.fold(0, |sum, (_, quantity)| sum + i64::from(*quantity))
}

/// Every recipe, those the player can craft first, then by level.
pub async fn craftables(player: &impl Playing, known: &Player) -> Result<Vec<Craftable>, DbErr> {
    let recipes = player.recipes().await?;
    let bag = contents(player.db(), known).await?;
    let mut craftables: Vec<Craftable> = recipes
        .into_iter()
        .map(|(recipe, made)| {
            let asked = ingredients(&recipe.ingredients).into_iter();
            let materials: Vec<Material> = asked
                .map(|asked| Material {
                    owned: owned_named(&bag, &asked.item_name),
                    name: asked.item_name,
                    asked: asked.quantity,
                })
                .collect();
            let is_ready = known.level >= recipe.level_required
                && known.balance >= recipe.coin_cost
                && !materials.iter().any(Material::is_missing);
            Craftable {
                recipe,
                made,
                materials,
                is_ready,
            }
        })
        .collect();
    craftables.sort_by_key(|one| (!one.is_ready, one.recipe.level_required));
    Ok(craftables)
}

/// Which creatures leave a material.
#[derive(Default)]
pub struct Sources {
    /// Those the player fought already.
    pub known: Vec<String>,
    /// How many others: naming them would tell what the bestiary hides.
    pub hidden: usize,
}

/// Where to find each of `names`; what nobody leaves is left out.
pub async fn sources(
    player: &impl Playing,
    names: &HashSet<&str>,
) -> Result<HashMap<String, Sources>, DbErr> {
    let mut sources: HashMap<String, Sources> = HashMap::new();
    if names.is_empty() {
        return Ok(sources);
    }
    let fought: Vec<String> =
        search!(Battles => GuildId eq player.data_id(), UserId eq player.user_id())
            .into_select()
            .select_only()
            .column(Battle::MonsterId)
            .distinct()
            .into_tuple()
            .all(player.db())
            .await?;
    let fought: HashSet<String> = fought.into_iter().collect();
    for loot in player.loots().await? {
        for drop in loot.drops {
            if !names.contains(drop.item_name.as_str()) {
                continue;
            }
            let source = sources.entry(drop.item_name).or_default();
            if fought.contains(&loot.creature.id) {
                source.known.push(loot.creature.signed());
            } else {
                source.hidden += 1;
            }
        }
    }
    Ok(sources)
}

struct Craft<'a> {
    recipe: &'a Recipe,
    materials: Vec<Ingredient>,
}

impl Purchase for Craft<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        self.recipe.coin_cost
    }

    fn too_poor(&self, _: i32, price: i32) -> Refusal {
        Refusal::counting("rpg_err_recipe_coins", &[("cost", i64::from(price))])
    }

    async fn check(&self, _: &DatabaseTransaction, player: &Player) -> Result<(), Stopped> {
        let level = self.recipe.level_required;
        if player.level < level {
            let values = [("level", i64::from(level))];
            return Err(Refusal::counting("rpg_err_recipe_level", &values).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let mut bag = contents(transaction, player).await?;
        for material in &self.materials {
            let owned = owned_named(&bag, &material.item_name);
            if owned < material.quantity {
                let (owned, needed) = (owned.to_string(), material.quantity.to_string());
                let values = [
                    ("item", material.item_name.as_str()),
                    ("owned", owned.as_str()),
                    ("needed", needed.as_str()),
                ];
                return Err(Refusal::of("rpg_err_material_short", &values).into());
            }
        }
        // The shipped version of a material goes before the one the server wrote.
        bag.sort_by_key(|(item, _)| item.guild_id.is_some());
        for material in &self.materials {
            self.consume(transaction, player, &bag, material).await?;
        }
        let made = &self.recipe.result_item_id;
        Ok(player.put(transaction, made, 1).await?)
    }
}

impl Craft<'_> {
    /// Takes one material out of the bag, from every item of its name. Neither the copy
    /// worn nor the forged ones are melted.
    async fn consume(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
        bag: &[(Item, i32)],
        material: &Ingredient,
    ) -> Result<(), Stopped> {
        let refused = |why| Stopped::from(Refusal::of(why, &[("item", &material.item_name)]));
        let mut left = i32::try_from(material.quantity).unwrap_or(i32::MAX);
        for (item, _) in bag {
            if item.name != material.item_name {
                continue;
            }
            let free = player.free_plain(transaction, &item.id).await?;
            let taken = Ord::min(left, free);
            if taken == 0 {
                continue;
            }
            if !player.lessen(transaction, &item.id, taken).await? {
                return Err(refused("rpg_err_material_missing"));
            }
            left -= taken;
        }
        if left > 0 {
            return Err(refused("rpg_err_material_plain"));
        }
        Ok(())
    }
}

/// Crafts the item of a recipe; gives it with what it cost.
pub async fn craft(player: &impl Playing, recipe_id: &str) -> Result<(Item, i32), Stopped> {
    let recipes = player.recipes().await?;
    let Some((recipe, made)) = recipes
        .into_iter()
        .find(|(recipe, _)| recipe.id == recipe_id)
    else {
        return Err(Refusal::of("rpg_err_recipe_missing", &[]).into());
    };
    let craft = Craft {
        materials: ingredients(&recipe.ingredients),
        recipe: &recipe,
    };
    let price = craft.buy(player).await?.price;

    let crafted = Gained {
        items_crafted: 1,
        ..Gained::default()
    };
    let (guild_id, user_id) = (player.guild_id(), player.user_id());
    daily_gains::count(player.db(), guild_id, user_id, crafted).await;
    player.count(Objective::ItemsCrafted, 1).await;
    player.count(Objective::CoinsSpent, i64::from(price)).await;
    Ok((made, price))
}
