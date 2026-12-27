//! `POST /economy/recipes` and `DELETE /economy/recipes/{recipe_id}`: the
//! recipes a server writes for its workshop. The shipped ones are shared by
//! every server: nobody changes them here.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition};

use crate::{answer_of, enter, formulaires::Recipe, record_write, refused};
use base_database::{db::read_column, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::{
    rpg_item,
    rpg_recipe::{ActiveModel, Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct RecipeInPath {
    recipe_id: String,
}

#[derive(Serialize)]
pub struct SavedRecipe {
    pub success: bool,
    pub recipe: Value,
}

fn invalid(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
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
pub async fn save_recipe(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(invalid("api.body_missing"));
    }
    let columns = Recipe::read(&body)?;
    let crafted_id = text(body.get("resultItemId"));

    let data_id = data_server(db, &member.guild_id).await;
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::ResultItemId.eq(crafted_id));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    let owner = async {
        match id {
            Some(id) => read_column::<Entity, _>(db, Column::GuildId, (Column::Id, id)).await,
            None => Ok(None),
        }
    };
    let (items, twins, owner) = tokio::try_join!(item_names(db, &data_id), twin.count(db), owner)?;
    let crafted = items
        .get(crafted_id)
        .ok_or_else(|| invalid("api.recipe_item_unknown"))?;
    let known: HashSet<&str> = items.values().map(String::as_str).collect();
    let ingredients = columns.ingredients.try_as_ref().and_then(Value::as_array);
    for ingredient in ingredients.into_iter().flatten() {
        let name = text(ingredient.get("itemName"));
        if !known.contains(name) {
            let why = tf("api.recipe_ingredient_unknown", &[name]);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        // It would multiply the item.
        if name == crafted.as_str() {
            return Err(invalid("api.recipe_ingredient_itself"));
        }
    }
    if twins > 0 {
        let why = tf("api.recipe_already_there", &[crafted]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (recipe, action, kind) = if let Some(id) = id {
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
    record_write(&engine, &member, kind, action, &recipe.id).await;
    Ok(Json(SavedRecipe {
        success: true,
        recipe: whole_row(&recipe),
    })
    .into_response())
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
    let recipe = Entity::find_by_id(recipe_id.as_str())
        .select_only()
        .columns([Column::GuildId, Column::ResultItemId])
        .into_tuple::<(Option<String>, String)>()
        .one(db)
        .await?;
    let (owner, crafted_id) = recipe.unzip();
    check_owner(owner, &data_id)?;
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
    record_write(&engine, &member, "Suppression", action, &name).await;
    Ok(answer_of("success", true))
}
