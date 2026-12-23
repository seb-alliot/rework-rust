//! `POST /economy/titles`, `DELETE /economy/titles/{title_id}` and its
//! `/owners`: the titles of a server, and who is given one.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{enter, refused, written};
use crate::{
    common::{
        db::now,
        format::is_discord_id,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, cut, length, text},
        whole_row::whole_row,
    },
    entities::{
        rpg_adventure_event as adventure, rpg_profile as player, rpg_profile_title as owned,
        rpg_title::{ActiveModel, Column, Entity, Model},
    },
    guild::{access::InGuild, network::data_server},
};

/// What fits above the portrait of the card.
const LONGEST_NAME: usize = 24;
const LONGEST_DESCRIPTION: usize = 200;
const USUAL_COLOR: &str = "#fbbf24";
const MOST_STAT: i32 = 1_000;
const MOST_HEALTH: i32 = 10_000;
/// In percentage points.
const MOST_CRITICAL: i32 = 25;

#[derive(Deserialize)]
pub struct TitleInPath {
    title_id: String,
}

#[derive(Deserialize)]
pub struct OwnerInPath {
    title_id: String,
    user_id: String,
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

async fn find(db: &ADb, data_id: &str, title_id: &str) -> Result<Model, Failure> {
    Entity::find_by_id(title_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.game_title_not_found"))
}

/// `POST /economy/titles`: adds a title, or writes the one whose `id` is sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let field = |name: &str| body.get(name);
    let name = text(field("name"));
    if name.is_empty() {
        let why = "api.game_title_name_missing";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    if length(name) > LONGEST_NAME {
        let why = tf("api.game_title_name_too_long", &[LONGEST_NAME]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let color = Some(text(field("color"))).filter(|color| is_color(color));
    let columns = ActiveModel {
        name: Set(name.to_string()),
        description: Set(cut(text(field("description")), LONGEST_DESCRIPTION).to_string()),
        color: Set(color.unwrap_or(USUAL_COLOR).to_ascii_lowercase()),
        attack_bonus: Set(clamped(field("attackBonus"), 0..=MOST_STAT, 0)),
        defense_bonus: Set(clamped(field("defenseBonus"), 0..=MOST_STAT, 0)),
        speed_bonus: Set(clamped(field("speedBonus"), 0..=MOST_STAT, 0)),
        health_bonus: Set(clamped(field("healthBonus"), 0..=MOST_HEALTH, 0)),
        crit_bonus: Set(clamped(field("critBonus"), 0..=MOST_CRITICAL, 0)),
        ..Default::default()
    };

    let data_id = data_server(db, &member.guild_id).await;
    let id = Some(text(field("id"))).filter(|id| !id.is_empty());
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
    written(&engine, &member, "Manuel", action, &title.name).await;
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

    written(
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
    written(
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
    written(&engine, &member, "Manuel", "Retrait titre RPG", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}
