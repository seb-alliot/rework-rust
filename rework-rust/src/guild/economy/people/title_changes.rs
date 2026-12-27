//! `POST /economy/titles`, `DELETE /economy/titles/{title_id}` and its
//! `/owners`: the titles of a server, and who is given one.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use crate::{answer_of, enter, formulaires::Title, many_rows::update_each, record_write, refused};
use base_database::{db::now, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::text};
use entities_games::{
    rpg_adventure_event as adventure, rpg_profile as player, rpg_profile_title as owned,
    rpg_title::{ActiveModel, Column, Entity},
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

/// The name of the title.
async fn find(db: &ADb, data_id: &str, title_id: &str) -> Result<String, Failure> {
    Entity::find_by_id(title_id)
        .select_only()
        .column(Column::Name)
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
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
    let known = async {
        match id {
            Some(id) => find(db, &data_id, id).await.map(Some),
            None => Ok(None),
        }
    };
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    let (known, twins) = tokio::join!(known, twin.count(db));
    known?;
    if twins? > 0 {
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
    Ok(answer_of("title", whole_row(&title)))
}

/// `choices` without the titles `is_gone` tells of; `None` when none gives one.
fn without_titles(mut choices: Value, is_gone: impl Fn(&str) -> bool) -> Option<Value> {
    let mut is_changed = false;
    for choice in choices.as_array_mut()? {
        let given = choice.get("titleId").and_then(Value::as_str);
        if given.is_some_and(&is_gone) {
            choice["titleId"] = Value::Null;
            is_changed = true;
        }
    }
    is_changed.then_some(choices)
}

/// Takes the titles `is_gone` tells of back from the journeys of the server.
pub(crate) async fn forget_in_journeys(
    db: &impl ConnectionTrait,
    data_id: &str,
    is_gone: impl Fn(&str) -> bool,
) -> Result<(), DbErr> {
    let adventures: Vec<(String, Value)> = adventure::Entity::find()
        .select_only()
        .columns([adventure::Column::Id, adventure::Column::Choices])
        .filter(adventure::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(db)
        .await?;
    let changed = adventures.into_iter().filter_map(|(id, choices)| {
        Some(adventure::ActiveModel {
            id: Unchanged(id),
            choices: Set(without_titles(choices, &is_gone)?),
            ..Default::default()
        })
    });
    let changed: Vec<adventure::ActiveModel> = changed.collect();
    let (id, choices) = (adventure::Column::Id, adventure::Column::Choices);
    update_each(db, id, &[choices], &changed).await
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
    forget_in_journeys(&transaction, &data_id, |given| given == title_id).await?;
    Entity::delete_by_id(title_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    record_write(&engine, &member, "Manuel", "Suppression titre RPG", &title).await;
    Ok(answer_of("success", true))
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
    let user_id = body.get("userId").and_then(Value::as_str);
    let user_id = user_id.unwrap_or_default();
    let (title, profile_id) = tokio::join!(
        find(db, &data_id, &title_id),
        character(db, &data_id, user_id),
    );
    let (title, profile_id) = (title?, profile_id?);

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

    let details = format!("{title} - membre {user_id}");
    record_write(
        &engine,
        &member,
        "Manuel",
        "Attribution titre RPG",
        &details,
    )
    .await;
    Ok(answer_of("success", true))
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
    let (title, profile_id) = tokio::join!(
        find(db, &data_id, &title_id),
        character(db, &data_id, &user_id),
    );
    let (title, profile_id) = (title?, profile_id?);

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

    let details = format!("{title} - membre {user_id}");
    record_write(&engine, &member, "Manuel", "Retrait titre RPG", &details).await;
    Ok(answer_of("success", true))
}
