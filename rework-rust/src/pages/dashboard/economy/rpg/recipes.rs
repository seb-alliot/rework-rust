//! What the players craft in the workshop.
use runique::prelude::*;

use super::{Known, kept::id_kept, prizes::saved_items};
use dashboard_frame::{
    economy::game_items::{self, Item, NamedItem},
    visit::member_visit::Visit,
};
use guild_economy::{formulaires::MOST_MATERIALS, objects::recipes};
use tools::{
    answers::route_answers::read_answer,
    discord::discord_text::{Piece, pieces},
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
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

#[derive(Deserialize, Serialize)]
struct Material {
    #[serde(rename(deserialize = "itemName"))]
    name: String,
    quantity: i64,
}

#[derive(Serialize)]
pub struct RecipesTab<'a> {
    recipes: Vec<Row<'a>>,
    /// There is nothing to craft without an item.
    may_add: bool,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Row<'a> {
    emoji: Vec<Piece>,
    name: &'a str,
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
pub struct Form<'a> {
    title: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    kept: String,
    made: &'a str,
    items: Vec<Choice>,
    materials: &'a [Material],
    offered: Vec<NamedItem>,
    most_materials: usize,
    cost: i64,
    level: i64,
}

/// What this tab reads.
pub struct Read {
    recipes: Vec<Recipe>,
    items: Vec<Item>,
}

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        let (answer, items) = tokio::join!(
            read_answer::<Answer>(recipes::read(visit.engine(), visit.member.clone())),
            saved_items(visit),
        );
        let Answer { recipes } = answer?;
        Some(Self { recipes, items })
    }

    /// The one the address asks for.
    pub fn form<'a>(&'a self, known: &Known) -> Option<Form<'a>> {
        let edited = known.asked.edit.as_deref().and_then(|id| {
            let own = |recipe: &&Recipe| recipe.id == id && recipe.editable;
            self.recipes.iter().find(own)
        });
        let is_written = known.may_manage
            && !self.items.is_empty()
            && (edited.is_some() || known.asked.new.is_some());
        is_written.then(|| Form::of(edited, &self.items, known))
    }
}

impl<'a> RecipesTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        Self {
            may_add: known.may_manage && !read.items.is_empty(),
            form: read.form(known),
            recipes: read
                .recipes
                .iter()
                .map(|recipe| Row::of(recipe, known))
                .collect(),
        }
    }
}

impl<'a> Row<'a> {
    fn of(recipe: &'a Recipe, known: &Known) -> Self {
        let name = &recipe.result_item.name;
        Self {
            emoji: pieces(&recipe.result_item.emoji),
            name,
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

impl<'a> Form<'a> {
    fn of(edited: Option<&'a Recipe>, items: &[Item], known: &Known) -> Self {
        let materials = edited.map_or(&[][..], |recipe| &recipe.ingredients);
        let is_picked = |item: &&Item| {
            item.kind == MATERIAL || materials.iter().any(|picked| picked.name == item.name)
        };
        let id = edited.map(|recipe| recipe.id.as_str());
        Self {
            title: text(if edited.is_some() {
                "eco_btn_edit"
            } else {
                "eco_recipe_new"
            }),
            saves: format!("{}/recipes/save", known.home),
            adds: known.adds("recipes", id),
            kept: id_kept(id),
            made: edited.map_or("", |recipe| &recipe.result_item_id),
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
