//! `POST /economy/dungeons`, `PATCH` and `DELETE
//! /economy/dungeons/{dungeon_id}`: the dungeons a server builds out of the
//! bosses of its bestiary.
use runique::axum::{body::Body, extract::FromRequest, http};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::dungeons::MOST_DUNGEONS;
use crate::{
    answer_of,
    creatures::known_monsters::{Bestiary, Creature},
    enter,
    formulaires::Dungeon,
    record_write, refused, refused_by_bot, refused_by_form,
    rewards::reward_checks::{check_items, check_role, check_titles, named},
};
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::{
    rpg_dungeon::{ActiveModel, Column, Entity},
    rpg_dungeon_run as run,
};
use guild_core::{access::InGuild, network::data_server};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct DungeonInPath {
    dungeon_id: String,
}

/// What `body` says of a dungeon, once everything it names is there.
async fn read(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    bestiary: &Bestiary<Creature>,
    body: &Value,
) -> Result<ActiveModel, Failure> {
    let columns = match Dungeon::read(body) {
        Ok(columns) => columns,
        Err(refusal) => return Err(refused_by_form(db, member, &refusal).await),
    };
    let bosses: HashSet<&str> = bestiary
        .shown()
        .filter(|monster| monster.is_boss)
        .map(|boss| boss.name.as_str())
        .collect();
    let floors = columns.boss_names.try_as_ref().and_then(Option::as_ref);
    let unknown = floors
        .into_iter()
        .flatten()
        .find(|name| !bosses.contains(name.as_str()));
    if let Some(unknown) = unknown {
        let why = "x5_dungeon_unknown_boss";
        let values = [("name", unknown.as_str())];
        return Err(refused_by_bot(db, member, WRONG, why, &values).await);
    }

    let given = |first, second| -> Vec<&str> {
        [named(first), named(second)]
            .into_iter()
            .flatten()
            .collect()
    };
    let names = given(
        &columns.completion_item_name,
        &columns.first_clear_item_name,
    );
    let ids = given(&columns.completion_title_id, &columns.first_clear_title_id);
    let (items, titles) = tokio::join!(
        check_items(db, member, data_id, &names),
        check_titles(db, data_id, &ids),
    );
    items.and(titles)?;
    for role_id in given(&columns.completion_role_id, &columns.first_clear_role_id) {
        check_role(db, member, role_id).await?;
    }
    Ok(columns)
}

/// The name of the dungeon.
async fn find(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    dungeon_id: &str,
) -> Result<String, Failure> {
    let dungeon = Entity::find_by_id(dungeon_id)
        .select_only()
        .columns([Column::GuildId, Column::Name])
        .into_tuple::<(String, String)>()
        .one(db)
        .await?;
    let (status, why) = match dungeon {
        Some((owner, name)) if owner == data_id => return Ok(name),
        Some(_) => (StatusCode::FORBIDDEN, "x5_dungeon_other_guild"),
        None => (StatusCode::NOT_FOUND, "x5_dungeon_not_found"),
    };
    Err(refused_by_bot(db, member, status, why, &[]).await)
}

/// `POST /economy/dungeons`: adds a dungeon, or writes the one whose `id` is
/// sent. A game under way keeps the floors it started with.
pub async fn save_dungeon(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let bestiary = Bestiary::<Creature>::of_server(db, &data_id).await?;
    if bestiary.shipped().next().is_none() {
        // The bot writes the monsters of its game the first time.
        return Ok(forward_to_bot(request).await);
    }
    let body = match JsonBody::from_request(request, &()).await {
        Ok(JsonBody(body)) => body,
        Err(refusal) => return Ok(refusal),
    };
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = read(db, &member, &data_id, &bestiary, &body).await?;

    let name = text(body.get("name"));
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let mut twin = search!(Entity => GuildId eq data_id.as_str(), Name eq name);
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    // The dungeon to change is there, or the server has room for another.
    let count = async {
        match id {
            Some(id) => find(db, &member, &data_id, id).await.map(|_| 0),
            None => {
                let of_server = search!(Entity => GuildId eq data_id.as_str());
                Ok(of_server.count(db).await?)
            }
        }
    };
    let (twins, count) = tokio::join!(twin.count(db), count);
    if twins? > 0 {
        let (status, why) = (StatusCode::CONFLICT, "x5_dungeon_name_taken");
        return Err(refused_by_bot(db, &member, status, why, &[("name", name)]).await);
    }

    let count = count?;
    let (dungeon, action) = if let Some(id) = id {
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification donjon RPG")
    } else {
        if count >= u64::from(MOST_DUNGEONS) {
            let most = MOST_DUNGEONS.to_string();
            let values = [("max", most.as_str())];
            let why = "x5_dungeon_max_per_guild";
            return Err(refused_by_bot(db, &member, WRONG, why, &values).await);
        }
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        (row.insert(db).await?, "Création donjon RPG")
    };
    let floors = dungeon.boss_names.as_ref().map_or(0, Vec::len);
    let details = format!("{} ({floors} étages)", dungeon.name);
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("dungeon", whole_row(&dungeon)))
}

/// `PATCH /economy/dungeons/{dungeon_id}`: `{ enabled }`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(DungeonInPath { dungeon_id }): Path<DungeonInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(is_open) = body.get("enabled").and_then(Value::as_bool) else {
        return Err(refused(WRONG, "api.game_switch_missing"));
    };
    let data_id = data_server(db, &member.guild_id).await;
    find(db, &member, &data_id, &dungeon_id).await?;
    let row = ActiveModel {
        id: Unchanged(dungeon_id),
        enabled: Set(is_open),
        ..Default::default()
    };
    let dungeon = row.update(db).await?;

    let action = if is_open {
        "Ouverture donjon RPG"
    } else {
        "Fermeture donjon RPG"
    };
    record_write(&engine, &member, "Manuel", action, &dungeon.name).await;
    Ok(answer_of("dungeon", whole_row(&dungeon)))
}

/// `DELETE /economy/dungeons/{dungeon_id}`. With games under way, the bot
/// does it: it pays their players first, with the rules of its game.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(DungeonInPath { dungeon_id }): Path<DungeonInPath>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let name = find(db, &member, &data_id, &dungeon_id).await?;
    let transaction = db.begin().await?;
    // Held until the end: no game starts in the dungeon meanwhile.
    Entity::find_by_id(dungeon_id.as_str())
        .select_only()
        .column(Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let under_way = search!(run::Entity =>
        DungeonId eq dungeon_id.as_str(), Status eq "ACTIVE")
    .into_select()
    .count(&transaction)
    .await?;
    if under_way > 0 {
        // Let go of first: the bot writes on the same row.
        transaction.rollback().await?;
        return Ok(forward_to_bot(request).await);
    }
    Entity::delete_by_id(dungeon_id).exec(&transaction).await?;
    transaction.commit().await?;

    let action = "Suppression donjon RPG";
    record_write(&engine, &member, "Manuel", action, &name).await;
    Ok(Json(json!({ "success": true, "settledRuns": 0 })).into_response())
}
