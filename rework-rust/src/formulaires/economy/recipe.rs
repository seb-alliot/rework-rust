//! `POST /api/dashboard/guilds/{guild_id}/economy/recipes`: what crafting an
//! item asks for (`guild::economy::recipe_changes::write`). `ingredients` goes
//! as JSON.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::{clamped, text},
    entities::rpg_recipe,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const MOST_INGREDIENTS: usize = 6;
const MOST_OF_ONE: i32 = 999;
const NUMBERS: [Number; 2] = [
    ("coin_cost", 0, 1_000_000, 0),
    ("level_required", 1, 100, 1),
];

#[form(schema = rpg_recipe, fields = [result_item_id, ingredients, coin_cost, level_required])]
pub struct Recipe;

impl Recipe {
    pub const NAME: &'static str = "recipe";
}

/// The ingredients sent, by the name of the item, each once.
fn ingredients_in(sent: &Value) -> Result<Value, String> {
    let refused = |why| Err(t(why).into_owned());
    let Some(sent) = sent.as_array() else {
        return refused("api.recipe_ingredients_invalid");
    };
    if sent.is_empty() {
        return refused("api.recipe_ingredient_missing");
    }
    if sent.len() > MOST_INGREDIENTS {
        let why = "api.recipe_too_many_ingredients";
        return Err(tf(why, &[MOST_INGREDIENTS]));
    }
    let mut known: Vec<&str> = Vec::with_capacity(sent.len());
    let mut ingredients = Vec::with_capacity(sent.len());
    for entry in sent {
        let name = text(entry.get("itemName"));
        if name.is_empty() {
            return refused("api.recipe_ingredient_unnamed");
        }
        if known.contains(&name) {
            return Err(tf("api.recipe_ingredient_twice", &[name]));
        }
        known.push(name);
        let quantity = clamped(entry.get("quantity"), 1..=MOST_OF_ONE, 1);
        ingredients.push(json!({ "itemName": name, "quantity": quantity }));
    }
    Ok(Value::Array(ingredients))
}

#[async_trait]
impl RuniqueForm for Recipe {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
        for (name, why) in [
            ("result_item_id", "api.recipe_item_missing"),
            ("ingredients", "api.recipe_ingredient_missing"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        if name != "ingredients" {
            return true;
        }
        let sent = self.cleaned::<Value>(name).unwrap_or_default();
        match ingredients_in(&sent) {
            Ok(ingredients) => {
                self.add_value(name, &ingredients.to_string());
                true
            }
            Err(why) => refuse_saying(self.forms_mut(), name, why),
        }
    }
}
