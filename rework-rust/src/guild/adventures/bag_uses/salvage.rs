//! Taking an item apart: half of what its recipe asks comes back.
use runique::{
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};

use super::parting::Parting;
use entities_games::{
    rpg_item::Model as Item,
    rpg_recipe::{Column as Recipe, Entity as Recipes},
};
use guild_economy::{formulaires::Ingredient, objects::recipes::ingredients};
use guild_progression::{
    players::{Character, Playing, bag::Bag, rewards::Rewarded},
    refusals::{Refusal, Stopped},
};

/// A material, and how many of it.
pub struct Material {
    pub name: String,
    pub quantity: i32,
}

/// What an item would give; `None` for one that can't be taken apart. The recipe of the
/// server counts before the one the game ships with.
pub async fn materials_of(
    player: &impl Playing,
    item: &Item,
) -> Result<Option<Vec<Material>>, DbErr> {
    if !item.salvageable {
        return Ok(None);
    }
    let of_server = Condition::any()
        .add(Recipe::GuildId.is_null())
        .add(Recipe::GuildId.eq(player.data_id()));
    // The shipped one has no server, which PostgreSQL puts last.
    let recipe = Recipes::find()
        .filter(Recipe::ResultItemId.eq(item.id.as_str()))
        .filter(of_server)
        .order_by_asc(Recipe::GuildId)
        .one(player.db())
        .await?;
    let asked = recipe.map(|recipe| ingredients(&recipe.ingredients));
    let returned = given_back(&asked.unwrap_or_default());
    Ok((!returned.is_empty()).then_some(returned))
}

/// Half of each ingredient. When none is asked twice, one of the main one.
fn given_back(asked: &[Ingredient]) -> Vec<Material> {
    let some_of = |ingredient: &Ingredient, quantity: i64| Material {
        name: ingredient.item_name.clone(),
        quantity: i32::try_from(quantity).unwrap_or(i32::MAX),
    };
    let halves: Vec<Material> = asked
        .iter()
        .filter(|ingredient| ingredient.quantity >= 2)
        .map(|ingredient| some_of(ingredient, ingredient.quantity / 2))
        .collect();
    if !halves.is_empty() {
        return halves;
    }
    let main = asked.iter().reduce(|main, ingredient| {
        if ingredient.quantity > main.quantity {
            ingredient
        } else {
            main
        }
    });
    main.map(|main| some_of(main, 1)).into_iter().collect()
}

/// What is taken apart.
pub struct Salvage<'a> {
    pub item: &'a Item,
    /// The forged copy, `None` for a plain one.
    pub copy_id: Option<&'a str>,
}

impl Parting for Salvage<'_> {
    const WORN: &'static str = "rpg_err_salvage_equipped";
    const ONLY_FORGED: &'static str = "rpg_err_salvage_forged_only";

    fn item_id(&self) -> &str {
        &self.item.id
    }

    fn copy_id(&self) -> Option<&str> {
        self.copy_id
    }
}

impl Salvage<'_> {
    /// Gives the materials back, each with how many of it.
    pub async fn conclude(&self, player: &impl Playing) -> Result<Vec<(Item, i32)>, Stopped> {
        let Some(materials) = materials_of(player, self.item).await? else {
            return Err(Refusal::of("rpg_err_salvage_impossible", &[]).into());
        };
        let mut returned = Vec::with_capacity(materials.len());
        for Material { name, quantity } in materials {
            let Some(material) = player.item_named(&name).await? else {
                return Err(Refusal::of("rpg_err_material_gone", &[("item", &name)]).into());
            };
            returned.push((material, quantity));
        }
        let known = player.player().await?;
        let transaction = player.db().begin().await?;
        let owner = known.hold(&transaction).await?;
        self.take_out(&transaction, &owner).await?;
        for (material, quantity) in &returned {
            owner.put(&transaction, &material.id, *quantity).await?;
        }
        transaction.commit().await?;
        Ok(returned)
    }
}
