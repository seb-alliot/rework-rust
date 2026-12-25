//! `POST /economy/titles`, `DELETE /economy/titles/{title_id}` and its
//! `/owners`: the titles of a server, and who is given one.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use crate::{enter, formulaires::Title, record_write, refused};
use base::common::{
    database::{db::now, whole_row::whole_row},
    web::{request::JsonBody, response::Failure, sent_values::text},
    writing::format::is_discord_id,
};
use entities_games::{
    rpg_adventure_event as adventure, rpg_profile as player, rpg_profile_title as owned,
    rpg_title::{ActiveModel, Column, Entity, Model},
};
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct TitleInPath {
    title_id: String,
}

#[derive(Deserialize)]
pub struct OwnerInPath {
    title_id: String,
    user_id: String,
}

async fn find(db: &ADb, data_id: &str, title_id: &str) -> Result<Model, Failure> {
    Entity::find_by_id(title_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.game_title_not_found"))
}

/// `POST /economy/titles`: adds a title, or writes the one whose `id` is sent.
pub async fn save_title(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let columns = Title::read(&body)?;
    let name = text(body.get("name"));

    let data_id = data_server(db, &member.guild_id).await;
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    if let Some(id) = id {
        find(db, &data_id, id).await?;
    }
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.count(db).await? > 0 {
        let why = tf("api.game_title_name_taken", &[name]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (title, action) = if let Some(id) = id {
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification titre RPG")
    } else {
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        (row.insert(db).await?, "Création titre RPG")
    };
    record_write(&engine, &member, "Manuel", action, &title.name).await;
    Ok(Json(json!({ "title": whole_row(&title) })).into_response())
}

/// `choices` without the title `title_id`; `None` when none gives it.
fn without_title(choices: &Value, title_id: &str) -> Option<Value> {
    let mut choices = choices.clone();
    let mut is_changed = false;
    for choice in choices.as_array_mut()? {
        if choice.get("titleId").and_then(Value::as_str) == Some(title_id) {
            choice["titleId"] = Value::Null;
            is_changed = true;
        }
    }
    is_changed.then_some(choices)
}

/// `DELETE /economy/titles/{title_id}`: the players lose it. The database
/// takes it back everywhere but from the journeys, which keep it in JSON.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TitleInPath { title_id }): Path<TitleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let title = find(db, &data_id, &title_id).await?;

    let transaction = db.begin().await?;
    let adventures: Vec<(String, Value)> = adventure::Entity::find()
        .select_only()
        .columns([adventure::Column::Id, adventure::Column::Choices])
        .filter(adventure::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(&transaction)
        .await?;
    for (id, choices) in adventures {
        if let Some(choices) = without_title(&choices, &title_id) {
            let row = adventure::ActiveModel {
                id: Unchanged(id),
                choices: Set(choices),
                ..Default::default()
            };
            row.update(&transaction).await?;
        }
    }
    Entity::delete_by_id(title_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    record_write(
        &engine,
        &member,
        "Manuel",
        "Suppression titre RPG",
        &title.name,
    )
    .await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// The character `user_id` plays on the server.
async fn character(db: &ADb, data_id: &str, user_id: &str) -> Result<String, Failure> {
    if !is_discord_id(user_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.game_member_invalid"));
    }
    player::Entity::find()
        .select_only()
        .column(player::Column::Id)
        .filter(player::Column::GuildId.eq(data_id))
        .filter(player::Column::UserId.eq(user_id))
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.game_character_missing"))
}

/// `POST /economy/titles/{title_id}/owners`: `{ userId }`. The first title a
/// player gets is worn at once.
pub async fn give(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TitleInPath { title_id }): Path<TitleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let title = find(db, &data_id, &title_id).await?;
    let user_id = body.get("userId").and_then(Value::as_str);
    let user_id = user_id.unwrap_or_default();
    let profile_id = character(db, &data_id, user_id).await?;

    let transaction = db.begin().await?;
    let added = owned::Entity::insert_many([owned::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        profile_id: Set(profile_id.clone()),
        title_id: Set(title_id.clone()),
        obtained_at: Set(now()),
    }])
    .on_conflict_do_nothing_on([owned::Column::ProfileId, owned::Column::TitleId])
    .exec_with_returning_many(&transaction)
    .await?;
    if !matches!(added, sea_orm::TryInsertResult::Inserted(added) if !added.is_empty()) {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.game_title_already_owned",
        ));
    }
    player::Entity::update_many()
        .col_expr(player::Column::ActiveTitleId, Expr::value(title_id))
        .col_expr(player::Column::UpdatedAt, Expr::value(now()))
        .filter(player::Column::Id.eq(profile_id))
        .filter(player::Column::ActiveTitleId.is_null())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("{} - membre {user_id}", title.name);
    record_write(
        &engine,
        &member,
        "Manuel",
        "Attribution titre RPG",
        &details,
    )
    .await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `DELETE /economy/titles/{title_id}/owners/{user_id}`.
pub async fn take_back(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(OwnerInPath { title_id, user_id }): Path<OwnerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let title = find(db, &data_id, &title_id).await?;
    let profile_id = character(db, &data_id, &user_id).await?;

    let transaction = db.begin().await?;
    owned::Entity::delete_many()
        .filter(owned::Column::ProfileId.eq(profile_id.as_str()))
        .filter(owned::Column::TitleId.eq(title_id.as_str()))
        .exec(&transaction)
        .await?;
    player::Entity::update_many()
        .col_expr(player::Column::ActiveTitleId, Expr::value(None::<String>))
        .col_expr(player::Column::UpdatedAt, Expr::value(now()))
        .filter(player::Column::Id.eq(profile_id))
        .filter(player::Column::ActiveTitleId.eq(title_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("{} - membre {user_id}", title.name);
    record_write(&engine, &member, "Manuel", "Retrait titre RPG", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}
