//! What the players craft in the workshop.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::Known;
use crate::formulaires::economy::role_playing::MOST_MATERIALS;
use crate::guild::economy;
use crate::guild::economy::recipes;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    economy::game_items::{self, Item, Items, NamedItem},
    shared::{
        discord_text::{Piece, pieces},
        form_choices::Choice,
        translated_texts::{number, text, text_with},
    },
};

const MATERIAL: &str = "MATERIAL";

/// `/economy/recipes`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    recipes: Vec<Recipe>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recipe {
    id: String,
    result_item_id: String,
    result_item: Made,
    ingredients: Vec<Material>,
    coin_cost: i64,
    level_required: i64,
    /// `false` for those every server has.
    editable: bool,
}

#[derive(Deserialize)]
struct Made {
    name: String,
    #[serde(default)]
    emoji: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Material {
    #[serde(rename(deserialize = "itemName"))]
    name: String,
    quantity: i64,
}

#[derive(Serialize)]
pub struct RecipesTab {
    recipes: Vec<Row>,
    /// There is nothing to craft without an item.
    may_add: bool,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Row {
    emoji: Vec<Piece>,
    name: String,
    materials: String,
    details: String,
    is_shipped: bool,
    own: Option<Own>,
}

#[derive(Serialize)]
struct Own {
    edit: String,
    delete: String,
}

#[derive(Serialize)]
struct Form {
    title: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    kept: String,
    made: String,
    items: Vec<Choice>,
    materials: Vec<Material>,
    offered: Vec<NamedItem>,
    most_materials: usize,
    cost: i64,
    level: i64,
}

impl RecipesTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, items) = tokio::join!(
            read_answer::<Answer>(recipes::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            read_answer::<Items>(economy::items::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
        );
        let recipes = answer?.recipes;
        let items = items.map(|answer| answer.items).unwrap_or_default();
        let edited = known.asked.edit.as_deref().and_then(|id| {
            let own = |recipe: &&Recipe| recipe.id == id && recipe.editable;
            recipes.iter().find(own)
        });
        let is_written = known.may_manage
            && !items.is_empty()
            && (edited.is_some() || known.asked.new.is_some());
        Some(Self {
            may_add: known.may_manage && !items.is_empty(),
            form: is_written.then(|| Form::of(edited, &items, known)),
            recipes: recipes
                .iter()
                .map(|recipe| Row::of(recipe, known))
                .collect(),
        })
    }
}

impl Row {
    fn of(recipe: &Recipe, known: &Known) -> Self {
        let name = &recipe.result_item.name;
        Self {
            emoji: pieces(&recipe.result_item.emoji),
            name: name.clone(),
            materials: recipe
                .ingredients
                .iter()
                .map(|material| format!("{} × {}", material.quantity, material.name))
                .collect::<Vec<_>>()
                .join(" + "),
            details: text_with(
                "eco_recipe_line",
                &[
                    ("level", &recipe.level_required.to_string()),
                    ("cost", &number(recipe.coin_cost)),
                ],
            ),
            is_shipped: !recipe.editable,
            own: (recipe.editable && known.may_manage).then(|| Own {
                edit: format!("{}?edit={}", known.address, recipe.id),
                delete: format!("{}/recipes/{}/delete", known.home, recipe.id),
            }),
        }
    }
}

impl Form {
    fn of(edited: Option<&Recipe>, items: &[Item], known: &Known) -> Self {
        let materials = edited.map_or_else(Vec::new, |recipe| recipe.ingredients.clone());
        let is_picked = |item: &&Item| {
            item.kind == MATERIAL || materials.iter().any(|picked| picked.name == item.name)
        };
        Self {
            title: text(if edited.is_some() {
                "eco_btn_edit"
            } else {
                "eco_recipe_new"
            }),
            saves: format!("{}/recipes/save", known.home),
            adds: known.adds("recipes", edited.map(|recipe| recipe.id.as_str())),
            kept: edited
                .map_or_else(|| json!({}), |recipe| json!({ "id": recipe.id }))
                .to_string(),
            made: edited
                .map(|recipe| recipe.result_item_id.clone())
                .unwrap_or_default(),
            items: game_items::choices(items),
            offered: game_items::by_name(
                items.iter().filter(is_picked),
                materials.iter().map(|material| material.name.as_str()),
            ),
            materials,
            most_materials: MOST_MATERIALS,
            cost: edited.map_or(0, |recipe| recipe.coin_cost),
            level: edited.map_or(1, |recipe| recipe.level_required),
        }
    }
}
