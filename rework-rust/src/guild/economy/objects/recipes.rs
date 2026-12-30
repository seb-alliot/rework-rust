//! `GET /economy/recipes`: what the workshop crafts on this server.
//!
//! A recipe of the server replaces the shipped one crafting the same item:
//! the page shows what a player will see, not both side by side.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;
use runique::sea_orm::{Condition, QueryTrait};

use crate::{enter, formulaires::Ingredient};
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_games::{
    rpg_item,
    rpg_recipe::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server_of};

/// A recipe asks for between one and 999 of an ingredient.
const QUANTITY: (f64, f64) = (1.0, 999.0);

/// The ingredients of a recipe. The first recipes stored them as JSON text,
/// later ones as a list: both are read. An entry without a name is left out.
pub(crate) fn ingredients(stored: &Value) -> Vec<Ingredient> {
    let parsed;
    let list = match stored {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
            &parsed
        }
        other => other,
    };
    let Some(list) = list.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let name = entry.get("itemName")?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            Some(Ingredient {
                item_name: name.to_string(),
                quantity: quantity(entry.get("quantity")),
            })
        })
        .collect()
}

/// A quantity as the bot reads it: a number or a text holding one, without
/// its decimals, within bounds; one for anything else.
fn quantity(stored: Option<&Value>) -> i64 {
    number(stored).map_or(1, |number| {
        number.trunc().clamp(QUANTITY.0, QUANTITY.1) as i64
    })
}

#[derive(Serialize)]
pub struct RecipesAnswer<'a> {
    pub recipes: Vec<ListedRecipe<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRecipe<'a> {
    pub id: &'a str,
    pub result_item_id: &'a str,
    pub result_item: Option<&'a ListedCraftedItem>,
    pub ingredients: Vec<Ingredient>,
    pub coin_cost: i32,
    pub level_required: i32,
    /// A shipped recipe is shown without being editable.
    pub editable: bool,
}

#[derive(Serialize)]
pub struct ListedCraftedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub rarity: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// `GET /economy/recipes`, by the level they ask for.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let of_server = || {
        Entity::find().filter(
            Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(data_id.as_str())),
        )
    };
    let recipes = of_server().order_by_asc(Column::LevelRequired).all(db);
    let crafted_ids = of_server()
        .select_only()
        .column(Column::ResultItemId)
        .into_query();
    let crafted_items = rpg_item::Entity::find()
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
            rpg_item::Column::Rarity,
            rpg_item::Column::Kind,
        ])
        .filter(rpg_item::Column::Id.in_subquery(crafted_ids))
        .into_tuple::<(String, String, String, String, String)>()
        .all(db);
    let (recipes, crafted_items) = tokio::try_join!(recipes, crafted_items)?;
    let replaced: HashSet<&str> = recipes
        .iter()
        .filter(|recipe| recipe.guild_id.is_some())
        .map(|recipe| recipe.result_item_id.as_str())
        .collect();
    let kept = recipes.iter().filter(|recipe| {
        recipe.guild_id.is_some() || !replaced.contains(recipe.result_item_id.as_str())
    });

    let crafted_items: HashMap<String, _> = crafted_items
        .into_iter()
        .map(|(id, name, emoji, rarity, kind)| {
            let shown = ListedCraftedItem {
                id: id.clone(),
                name,
                emoji,
                rarity,
                kind,
            };
            (id, shown)
        })
        .collect();

    let recipes = kept.map(|recipe| ListedRecipe {
        id: &recipe.id,
        result_item_id: &recipe.result_item_id,
        result_item: crafted_items.get(&recipe.result_item_id),
        ingredients: ingredients(&recipe.ingredients),
        coin_cost: recipe.coin_cost,
        level_required: recipe.level_required,
        editable: recipe.guild_id.as_deref() == Some(data_id.as_str()),
    });
    let recipes = recipes.collect();
    Ok(Json(RecipesAnswer { recipes }).into_response())
}
