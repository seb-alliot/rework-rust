//! What crafting an item asks for: `/rpg/recipes/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/recipes`
//! (`guild::economy::recipe_changes::save_recipe`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use crate::formulaires::{bad_request, general::role_playing::KEPT};
use base_web::response::Failure;
use base_writing::sent_values::{clamped, text};
use entities_games::rpg_recipe::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Json, Number, Words},
    describe,
};

/// The list of lines of the form.
pub const MATERIALS: &str = "ingredients";
pub const MOST_MATERIALS: usize = 6;
const MOST_OF_ONE: i32 = 999;
const MOST_COINS: i32 = 1_000_000;
const HIGHEST_LEVEL: i32 = 100;

#[form(schema = rpg_recipe, fields = [result_item_id, coin_cost, level_required])]
pub struct Recipe;

impl PageForm for Recipe {
    const NAME: &'static str = "recipe_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("resultItemId", Words),
        ("coinCost", Number),
        ("levelRequired", Number),
    ];
    const LISTS: &'static [List] = &[List {
        name: MATERIALS,
        most: MOST_MATERIALS,
        fields: &[("itemName", Words), ("quantity", Number)],
        lists: &[],
    }];
}

impl RuniqueForm for Recipe {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl Recipe {
    /// What `sent` says of a recipe. The route checks that its items are there.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let crafted_id = text(sent.get("resultItemId"));
        if crafted_id.is_empty() {
            return Err(bad_request("api.recipe_item_missing"));
        }
        Ok(ActiveModel {
            result_item_id: Set(crafted_id.to_string()),
            ingredients: Set(ingredients(sent.get(MATERIALS))?),
            coin_cost: Set(clamped(sent.get("coinCost"), 0..=MOST_COINS, 0)),
            level_required: Set(clamped(sent.get("levelRequired"), 1..=HIGHEST_LEVEL, 1)),
            ..Default::default()
        })
    }
}

/// An ingredient, as a recipe keeps it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    pub item_name: String,
    pub quantity: i64,
}

/// The ingredients sent, by the name of the item, each once.
fn ingredients(sent: Option<&Value>) -> Result<Value, Failure> {
    let sent = match sent {
        Some(sent) => sent
            .as_array()
            .ok_or_else(|| bad_request("api.recipe_ingredients_invalid"))?
            .as_slice(),
        None => &[],
    };
    if sent.is_empty() {
        return Err(bad_request("api.recipe_ingredient_missing"));
    }
    if sent.len() > MOST_MATERIALS {
        let why = tf("api.recipe_too_many_ingredients", &[MOST_MATERIALS]);
        return Err(Failure::wrong_saying(&why));
    }
    let mut known: Vec<&str> = Vec::with_capacity(sent.len());
    let mut ingredients = Vec::with_capacity(sent.len());
    for entry in sent {
        let name = text(entry.get("itemName"));
        if name.is_empty() {
            return Err(bad_request("api.recipe_ingredient_unnamed"));
        }
        if known.contains(&name) {
            return Err(Failure::wrong_saying(&tf(
                "api.recipe_ingredient_twice",
                &[name],
            )));
        }
        known.push(name);
        ingredients.push(Ingredient {
            item_name: name.to_string(),
            quantity: i64::from(clamped(entry.get("quantity"), 1..=MOST_OF_ONE, 1)),
        });
    }
    Ok(json!(ingredients))
}
