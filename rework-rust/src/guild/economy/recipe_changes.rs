//! `POST /economy/recipes` and `DELETE /economy/recipes/{recipe_id}`: the
//! recipes a server writes for its workshop. The shipped ones are shared by
//! every server: nobody changes them here.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition};

use super::{enter, refused, written};
use crate::{
    common::{
        db::read_column,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, text},
        whole_row::whole_row,
    },
    entities::{
        rpg_item,
        rpg_recipe::{ActiveModel, Column, Entity},
    },
    guild::{access::InGuild, network::data_server},
};

const MOST_INGREDIENTS: usize = 6;
const MOST_OF_ONE: i32 = 999;
const MOST_COINS: i32 = 1_000_000;
const HIGHEST_LEVEL: i32 = 100;

#[derive(Deserialize)]
pub struct RecipeInPath {
    recipe_id: String,
}

fn invalid(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// The ingredients sent, by the name of the item, each once.
fn ingredients(sent: Option<&Value>) -> Result<Vec<(&str, i32)>, Failure> {
    let sent = match sent {
        Some(sent) => sent
            .as_array()
            .ok_or_else(|| invalid("api.recipe_ingredients_invalid"))?
            .as_slice(),
        None => &[],
    };
    if sent.is_empty() {
        return Err(invalid("api.recipe_ingredient_missing"));
    }
    if sent.len() > MOST_INGREDIENTS {
        let why = tf("api.recipe_too_many_ingredients", &[MOST_INGREDIENTS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let mut ingredients: Vec<(&str, i32)> = Vec::with_capacity(sent.len());
    for entry in sent {
        let name = text(entry.get("itemName"));
        if name.is_empty() {
            return Err(invalid("api.recipe_ingredient_unnamed"));
        }
        if ingredients.iter().any(|(known, _)| *known == name) {
            let why = tf("api.recipe_ingredient_twice", &[name]);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        ingredients.push((name, clamped(entry.get("quantity"), 1..=MOST_OF_ONE, 1)));
    }
    Ok(ingredients)
}

/// Refuses a recipe that doesn't exist, is shipped, or is another server's.
fn check_owner(owner: Option<Option<String>>, data_id: &str) -> Result<(), Failure> {
    match owner {
        None => Err(refused(StatusCode::NOT_FOUND, "api.recipe_not_found")),
        Some(None) => Err(refused(StatusCode::FORBIDDEN, "api.recipe_shipped")),
        Some(Some(owner)) if owner != data_id => {
            Err(refused(StatusCode::FORBIDDEN, "api.recipe_elsewhere"))
        }
        Some(Some(_)) => Ok(()),
    }
}

/// The names of the items the server has, by their identifier.
async fn item_names(db: &ADb, data_id: &str) -> Result<HashMap<String, String>, DbErr> {
    let items = rpg_item::Entity::find()
        .select_only()
        .columns([rpg_item::Column::Id, rpg_item::Column::Name])
        .filter(
            Condition::any()
                .add(rpg_item::Column::GuildId.is_null())
                .add(rpg_item::Column::GuildId.eq(data_id)),
        )
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    Ok(items.into_iter().collect())
}

/// `POST /economy/recipes`: adds a recipe, or writes the one whose `id` is
/// sent. An item has one recipe a server.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(invalid("api.body_missing"));
    }
    let crafted_id = text(body.get("resultItemId"));
    if crafted_id.is_empty() {
        return Err(invalid("api.recipe_item_missing"));
    }
    let ingredients = ingredients(body.get("ingredients"))?;

    let data_id = data_server(db, &member.guild_id).await;
    let items = item_names(db, &data_id).await?;
    let crafted = items
        .get(crafted_id)
        .ok_or_else(|| invalid("api.recipe_item_unknown"))?;
    let known: HashSet<&str> = items.values().map(String::as_str).collect();
    for (name, _) in &ingredients {
        if !known.contains(name) {
            let why = tf("api.recipe_ingredient_unknown", &[name]);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        // It would multiply the item.
        if *name == crafted.as_str() {
            return Err(invalid("api.recipe_ingredient_itself"));
        }
    }

    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::ResultItemId.eq(crafted_id));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.count(db).await? > 0 {
        let why = tf("api.recipe_already_there", &[crafted]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let ingredients: Vec<Value> = ingredients
        .into_iter()
        .map(|(name, quantity)| json!({ "itemName": name, "quantity": quantity }))
        .collect();
    let columns = ActiveModel {
        result_item_id: Set(crafted_id.to_string()),
        ingredients: Set(Value::Array(ingredients)),
        coin_cost: Set(clamped(body.get("coinCost"), 0..=MOST_COINS, 0)),
        level_required: Set(clamped(body.get("levelRequired"), 1..=HIGHEST_LEVEL, 1)),
        ..Default::default()
    };
    let (recipe, action, kind) = if let Some(id) = id {
        let owner = read_column::<Entity, _>(db, Column::GuildId, (Column::Id, id)).await?;
        check_owner(owner, &data_id)?;
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        let recipe = row.update(db).await?;
        (recipe, "Modification recette RPG", "Modification")
    } else {
        let row = ActiveModel {
            guild_id: Set(Some(data_id)),
            ..columns
        };
        (row.insert(db).await?, "Création recette RPG", "Création")
    };
    written(&engine, &member, kind, action, &recipe.id).await;
    Ok(Json(json!({ "success": true, "recipe": whole_row(&recipe) })).into_response())
}

/// `DELETE /economy/recipes/{recipe_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RecipeInPath { recipe_id }): Path<RecipeInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let recipe = Entity::find_by_id(recipe_id.as_str()).one(db).await?;
    let owner = recipe.as_ref().map(|recipe| recipe.guild_id.clone());
    check_owner(owner, &data_id)?;
    let crafted_id = recipe.map(|recipe| recipe.result_item_id);
    let crafted_id = crafted_id.unwrap_or_default();
    let name = read_column::<rpg_item::Entity, String>(
        db,
        rpg_item::Column::Name,
        (rpg_item::Column::Id, &crafted_id),
    )
    .await?
    .unwrap_or_default();
    Entity::delete_by_id(recipe_id.as_str()).exec(db).await?;

    let action = "Suppression recette RPG";
    written(&engine, &member, "Suppression", action, &name).await;
    Ok(Json(json!({ "success": true })).into_response())
}
