//! `POST /economy/dungeons`, `PATCH` and `DELETE
//! /economy/dungeons/{dungeon_id}`: the dungeons a server builds out of the
//! bosses of its bestiary.
use std::ops::RangeInclusive;

use runique::axum::{body::Body, extract::FromRequest, http};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{
    bestiary::Bestiary,
    dungeons::{MOST_DUNGEONS, MOST_FLOORS},
    enter, refused, refused_by_bot,
    reward_checks::{check_items, check_role, check_titles},
    written,
};
use crate::{
    bot::relay::forward_to_bot,
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, length, text},
        whole_row::whole_row,
    },
    entities::{
        rpg_dungeon::{ActiveModel, Column, Entity, Model},
        rpg_dungeon_run as run,
    },
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const USUAL_EMOJI: &str = "🏰";

const LEVEL: RangeInclusive<i32> = 1..=1_000;
const ENERGY: RangeInclusive<i32> = 0..=1_000;
const WAIT_HOURS: RangeInclusive<i32> = 0..=720;
const REWARD: RangeInclusive<i32> = 0..=1_000_000;

#[derive(Deserialize)]
pub struct DungeonInPath {
    dungeon_id: String,
}

/// Refuses in the words of the bot, `most` being the limit it tells.
async fn refuse(db: &ADb, member: &InGuild, why: &str, most: usize) -> Failure {
    let most = most.to_string();
    refused_by_bot(db, member, WRONG, why, &[("max", most.as_str())]).await
}

/// What `body` says of a dungeon, once everything it names is there.
async fn read(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    bestiary: &Bestiary,
    body: &Value,
) -> Result<ActiveModel, Failure> {
    let field = |name: &str| body.get(name);
    let name = text(field("name"));
    if name.is_empty() {
        return Err(refuse(db, member, "x5_dungeon_policy_name_required", 0).await);
    }
    if length(name) > LONGEST_NAME {
        let why = "x5_dungeon_policy_name_too_long";
        return Err(refuse(db, member, why, LONGEST_NAME).await);
    }
    let description = text(field("description"));
    if length(description) > LONGEST_DESCRIPTION {
        let why = "x5_dungeon_policy_description_too_long";
        return Err(refuse(db, member, why, LONGEST_DESCRIPTION).await);
    }
    let Some(floors) = field("bossNames").and_then(Value::as_array) else {
        return Err(refuse(db, member, "x5_dungeon_policy_floors_invalid", 0).await);
    };
    // The same boss may come back on several floors.
    let floors: Vec<&str> = floors.iter().map(|name| text(Some(name))).collect();
    if floors.iter().any(|name| name.is_empty()) {
        return Err(refuse(db, member, "x5_dungeon_policy_floor_needs_boss", 0).await);
    }
    if floors.is_empty() {
        return Err(refuse(db, member, "x5_dungeon_policy_min_floor", 0).await);
    }
    if floors.len() > usize::from(MOST_FLOORS) {
        let why = "x5_dungeon_policy_max_floors";
        return Err(refuse(db, member, why, usize::from(MOST_FLOORS)).await);
    }
    let bosses: HashSet<&str> = bestiary
        .shown()
        .filter(|monster| monster.is_boss)
        .map(|boss| boss.name.as_str())
        .collect();
    if let Some(unknown) = floors.iter().find(|name| !bosses.contains(**name)) {
        let why = "x5_dungeon_unknown_boss";
        let values = [("name", *unknown)];
        return Err(refused_by_bot(db, member, WRONG, why, &values).await);
    }

    let filled = |name: &str| Some(text(field(name))).filter(|value| !value.is_empty());
    let given = |first: &str, second: &str| {
        let given = [filled(first), filled(second)];
        let owned = given.map(|value| value.map(str::to_string));
        (given.into_iter().flatten().collect::<Vec<&str>>(), owned)
    };
    let (names, [item, first_item]) = given("completionItemName", "firstClearItemName");
    check_items(db, member, data_id, &names).await?;
    let (ids, [title, first_title]) = given("completionTitleId", "firstClearTitleId");
    check_titles(db, data_id, &ids).await?;
    let (ids, [role, first_role]) = given("completionRoleId", "firstClearRoleId");
    for role_id in ids {
        check_role(db, member, role_id).await?;
    }

    let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
    Ok(ActiveModel {
        name: Set(name.to_string()),
        description: Set(description.to_string()),
        emoji: Set(filled("emoji").unwrap_or(USUAL_EMOJI).to_string()),
        level_required: number("levelRequired", LEVEL, 1),
        energy_cost: number("energyCost", ENERGY, 40),
        cooldown_hours: number("cooldownHours", WAIT_HOURS, 24),
        boss_names: Set(Some(floors.into_iter().map(str::to_string).collect())),
        completion_coins: number("completionCoins", REWARD, 0),
        completion_xp: number("completionXp", REWARD, 0),
        completion_item_name: Set(item),
        completion_title_id: Set(title),
        completion_role_id: Set(role),
        first_clear_coins: number("firstClearCoins", REWARD, 0),
        first_clear_xp: number("firstClearXp", REWARD, 0),
        first_clear_item_name: Set(first_item),
        first_clear_title_id: Set(first_title),
        first_clear_role_id: Set(first_role),
        enabled: Set(field("enabled") != Some(&Value::Bool(false))),
        ..Default::default()
    })
}

async fn find(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    dungeon_id: &str,
) -> Result<Model, Failure> {
    let dungeon = Entity::find_by_id(dungeon_id).one(db).await?;
    let (status, why) = match dungeon {
        Some(dungeon) if dungeon.guild_id == data_id => return Ok(dungeon),
        Some(_) => (StatusCode::FORBIDDEN, "x5_dungeon_other_guild"),
        None => (StatusCode::NOT_FOUND, "x5_dungeon_not_found"),
    };
    Err(refused_by_bot(db, member, status, why, &[]).await)
}

/// `POST /economy/dungeons`: adds a dungeon, or writes the one whose `id` is
/// sent. A game under way keeps the floors it started with.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let bestiary = Bestiary::of_server(db, &data_id).await?;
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
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.count(db).await? > 0 {
        let (status, why) = (StatusCode::CONFLICT, "x5_dungeon_name_taken");
        return Err(refused_by_bot(db, &member, status, why, &[("name", name)]).await);
    }

    let (dungeon, action) = if let Some(id) = id {
        find(db, &member, &data_id, id).await?;
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification donjon RPG")
    } else {
        let count = Entity::find()
            .filter(Column::GuildId.eq(data_id.as_str()))
            .count(db)
            .await?;
        if count >= u64::from(MOST_DUNGEONS) {
            let why = "x5_dungeon_max_per_guild";
            return Err(refuse(db, &member, why, usize::from(MOST_DUNGEONS)).await);
        }
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        (row.insert(db).await?, "Création donjon RPG")
    };
    let floors = dungeon.boss_names.as_ref().map_or(0, Vec::len);
    let details = format!("{} ({floors} étages)", dungeon.name);
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "dungeon": whole_row(&dungeon) })).into_response())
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
    written(&engine, &member, "Manuel", action, &dungeon.name).await;
    Ok(Json(json!({ "dungeon": whole_row(&dungeon) })).into_response())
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
    let dungeon = find(db, &member, &data_id, &dungeon_id).await?;
    let under_way = run::Entity::find()
        .filter(run::Column::DungeonId.eq(dungeon_id.as_str()))
        .filter(run::Column::Status.eq("ACTIVE"))
        .count(db)
        .await?;
    if under_way > 0 {
        return Ok(forward_to_bot(request).await);
    }
    Entity::delete_by_id(dungeon_id).exec(db).await?;

    let action = "Suppression donjon RPG";
    written(&engine, &member, "Manuel", action, &dungeon.name).await;
    Ok(Json(json!({ "success": true, "settledRuns": 0 })).into_response())
}
