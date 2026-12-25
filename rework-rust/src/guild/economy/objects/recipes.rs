//! `GET /economy/recipes`: what the workshop crafts on this server.
//!
//! A recipe of the server replaces the shipped one crafting the same item:
//! the page shows what a player will see, not both side by side.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::Condition;

use crate::enter;
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_games::{
    rpg_item,
    rpg_recipe::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

/// A recipe asks for between one and 999 of an ingredient.
const QUANTITY: (f64, f64) = (1.0, 999.0);

/// The ingredients of a recipe. The first recipes stored them as JSON text,
/// later ones as a list: both are read. An entry without a name is left out.
pub(crate) fn ingredients(stored: &Value) -> Vec<Value> {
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
            Some(json!({ "itemName": name, "quantity": quantity(entry.get("quantity")) }))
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
pub struct RecipesAnswer {
    pub recipes: Vec<Value>,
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
    let data_id = data_server(db, &member.guild_id).await;

    let recipes = Entity::find()
        .filter(
            Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(data_id.as_str())),
        )
        .order_by_asc(Column::LevelRequired)
        .all(db)
        .await?;
    let replaced: HashSet<&str> = recipes
        .iter()
        .filter(|recipe| recipe.guild_id.is_some())
        .map(|recipe| recipe.result_item_id.as_str())
        .collect();
    let kept: Vec<_> = recipes
        .iter()
        .filter(|recipe| {
            recipe.guild_id.is_some() || !replaced.contains(recipe.result_item_id.as_str())
        })
        .collect();

    let crafted: Vec<&str> = kept
        .iter()
        .map(|recipe| recipe.result_item_id.as_str())
        .collect();
    let crafted_items: HashMap<String, _> = rpg_item::Entity::find()
        .filter(rpg_item::Column::Id.is_in(crafted))
        .all(db)
        .await?
        .into_iter()
        .map(|item| {
            let shown = ListedCraftedItem {
                id: item.id.clone(),
                name: item.name.clone(),
                emoji: item.emoji.clone(),
                rarity: item.rarity.clone(),
                kind: item.kind.clone(),
            };
            (item.id, shown)
        })
        .collect();

    let recipes: Vec<_> = kept
        .iter()
        .map(|recipe| {
            json!({
                "id": recipe.id,
                "resultItemId": recipe.result_item_id,
                "resultItem": crafted_items.get(&recipe.result_item_id),
                "ingredients": ingredients(&recipe.ingredients),
                "coinCost": recipe.coin_cost,
                "levelRequired": recipe.level_required,
                // A shipped recipe is shown without being editable.
                "editable": recipe.guild_id.as_deref() == Some(data_id.as_str()),
            })
        })
        .collect();
    Ok(Json(RecipesAnswer {
        recipes: recipes.clone(),
    })
    .into_response())
}
