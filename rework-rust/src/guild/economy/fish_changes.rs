//! `POST /economy/fish`, `PATCH` and `DELETE /economy/fish/{key}`: what a
//! server changes in the species that are fished on it.
//!
//! The key of a species is the identifier of its row, or `default:<name>` for
//! a shipped one the server never touched. The catches name their species:
//! a shipped one keeps its name, and renaming another renames its catches.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{
    enter,
    fish::{RARITIES, SHIPPED, is_shipped},
    refused, refused_by_bot, written,
};
use crate::{
    common::{
        db::create_or_change,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, length, text},
        whole_row::whole_row,
    },
    entities::{
        rpg_fish::{ActiveModel, Column, Entity, Model},
        rpg_fish_catch as fish_catch,
    },
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const SHIPPED_KEY: &str = "default:";
const LONGEST_NAME: usize = 40;
const MOST_CREATED: u64 = 30;
const USUAL_EMOJI: &str = "🐟";
const USUAL_RARITY: &str = "COMMON";
const HIGHEST_VALUE: i32 = 100_000;
const MOST_XP: i32 = 10_000;

#[derive(Deserialize)]
pub struct FishInPath {
    key: String,
}

/// What `body` says of a species.
async fn read(db: &ADb, member: &InGuild, body: &Value) -> Result<ActiveModel, Failure> {
    let name = text(body.get("name"));
    if name.is_empty() {
        return Err(refused_by_bot(db, member, WRONG, "x5_fish_name_required", &[]).await);
    }
    if length(name) > LONGEST_NAME {
        let most = LONGEST_NAME.to_string();
        let values = [("max", most.as_str())];
        return Err(refused_by_bot(db, member, WRONG, "x5_fish_name_too_long", &values).await);
    }
    let rarity = body
        .get("rarity")
        .map_or(USUAL_RARITY, |rarity| rarity.as_str().unwrap_or_default());
    if !RARITIES.iter().any(|(known, _)| *known == rarity) {
        let known: Vec<&str> = RARITIES.iter().map(|(known, _)| *known).collect();
        let known = known.join(", ");
        let values = [("values", known.as_str())];
        return Err(refused_by_bot(db, member, WRONG, "x5_fish_rarity_unknown", &values).await);
    }
    let emoji = Some(text(body.get("emoji"))).filter(|emoji| !emoji.is_empty());
    Ok(ActiveModel {
        name: Set(name.to_string()),
        emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
        rarity: Set(rarity.to_string()),
        value: Set(clamped(body.get("value"), 0..=HIGHEST_VALUE, 5)),
        xp: Set(clamped(body.get("xp"), 0..=MOST_XP, 5)),
        enabled: Set(body.get("enabled") != Some(&Value::Bool(false))),
        ..Default::default()
    })
}

/// What a key names.
enum Species {
    /// A shipped one, with the row of the server replacing it.
    Shipped(String, Option<Model>),
    /// One the server created.
    Created(Model),
}

async fn named(db: &ADb, data_id: &str, name: &str) -> Result<Option<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Name.eq(name))
        .one(db)
        .await
}

async fn find(db: &ADb, member: &InGuild, data_id: &str, key: &str) -> Result<Species, Failure> {
    let (status, why) = if let Some(name) = key.strip_prefix(SHIPPED_KEY) {
        if is_shipped(name) {
            let row = named(db, data_id, name).await?;
            return Ok(Species::Shipped(name.to_string(), row));
        }
        (StatusCode::NOT_FOUND, "x5_fish_not_found")
    } else {
        match Entity::find_by_id(key).one(db).await? {
            Some(row) if row.guild_id != data_id => (StatusCode::FORBIDDEN, "x5_fish_other_guild"),
            Some(row) if is_shipped(&row.name) => {
                return Ok(Species::Shipped(row.name.clone(), Some(row)));
            }
            Some(row) => return Ok(Species::Created(row)),
            None => (StatusCode::NOT_FOUND, "x5_fish_not_found"),
        }
    };
    Err(refused_by_bot(db, member, status, why, &[]).await)
}

/// Refuses the name of a shipped species, and one the server already uses.
async fn check_free(db: &ADb, member: &InGuild, data_id: &str, name: &str) -> Result<(), Failure> {
    let why = if is_shipped(name) {
        "x5_fish_default_name_taken"
    } else if named(db, data_id, name).await?.is_some() {
        "x5_fish_name_taken"
    } else {
        return Ok(());
    };
    let status = StatusCode::CONFLICT;
    Err(refused_by_bot(db, member, status, why, &[("name", name)]).await)
}

/// Writes a species the server created, and its catches under its new name.
async fn change(db: &ADb, before: Model, columns: ActiveModel) -> Result<Model, DbErr> {
    let transaction = db.begin().await?;
    let row = ActiveModel {
        id: Unchanged(before.id),
        ..columns
    };
    let fish = row.update(&transaction).await?;
    if fish.name != before.name {
        fish_catch::Entity::update_many()
            .col_expr(fish_catch::Column::FishName, Expr::value(fish.name.clone()))
            .col_expr(
                fish_catch::Column::FishEmoji,
                Expr::value(fish.emoji.clone()),
            )
            .filter(fish_catch::Column::GuildId.eq(before.guild_id))
            .filter(fish_catch::Column::FishName.eq(before.name))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(fish)
}

/// `POST /economy/fish`: adds a species, or writes the one whose `key` is
/// sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = read(db, &member, &body).await?;
    let name = text(body.get("name"));
    let data_id = data_server(db, &member.guild_id).await;
    let key = body.get("key").and_then(Value::as_str);
    let species = match key.filter(|key| !key.is_empty()) {
        Some(key) => Some(find(db, &member, &data_id, key).await?),
        None => None,
    };
    let columns = ActiveModel {
        guild_id: Set(data_id.clone()),
        ..columns
    };

    let is_new = species.is_none();
    let fish = match species {
        None => {
            check_free(db, &member, &data_id, name).await?;
            let shipped = SHIPPED.iter().map(|(name, ..)| *name);
            let created = Entity::find()
                .filter(Column::GuildId.eq(data_id.as_str()))
                .filter(Column::Name.is_not_in(shipped))
                .count(db)
                .await?;
            if created >= MOST_CREATED {
                let most = MOST_CREATED.to_string();
                let values = [("max", most.as_str())];
                let why = "x5_fish_max_created";
                return Err(refused_by_bot(db, &member, WRONG, why, &values).await);
            }
            columns.insert(db).await?
        }
        Some(Species::Shipped(shipped, _)) => {
            if name != shipped {
                let why = "x5_fish_default_rename";
                return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
            }
            create_or_change(db, columns, &[Column::GuildId, Column::Name]).await?
        }
        Some(Species::Created(before)) => {
            if name != before.name {
                check_free(db, &member, &data_id, name).await?;
            }
            change(db, before, columns).await?
        }
    };
    let action = if is_new {
        "Création poisson RPG"
    } else {
        "Modification poisson RPG"
    };
    let details = format!("{} ({})", fish.name, fish.rarity);
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "fish": whole_row(&fish) })).into_response())
}

/// `PATCH /economy/fish/{key}`: `{ enabled }`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FishInPath { key }): Path<FishInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(is_on) = body.get("enabled").and_then(Value::as_bool) else {
        return Err(refused(WRONG, "api.game_switch_missing"));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let fish = match find(db, &member, &data_id, &key).await? {
        Species::Created(row) | Species::Shipped(_, Some(row)) => {
            let row = ActiveModel {
                id: Unchanged(row.id),
                enabled: Set(is_on),
                ..Default::default()
            };
            row.update(db).await?
        }
        Species::Shipped(shipped, None) => {
            let known = SHIPPED.iter().find(|(name, ..)| *name == shipped);
            let Some(&(name, emoji, rarity, value, xp)) = known else {
                let (status, why) = (StatusCode::NOT_FOUND, "x5_fish_not_found");
                return Err(refused_by_bot(db, &member, status, why, &[]).await);
            };
            let row = ActiveModel {
                guild_id: Set(data_id),
                name: Set(name.to_string()),
                emoji: Set(emoji.to_string()),
                rarity: Set(rarity.to_string()),
                value: Set(i32::from(value)),
                xp: Set(i32::from(xp)),
                enabled: Set(is_on),
                ..Default::default()
            };
            row.insert(db).await?
        }
    };
    let action = if is_on {
        "Réactivation poisson RPG"
    } else {
        "Désactivation poisson RPG"
    };
    written(&engine, &member, "Manuel", action, &fish.name).await;
    Ok(Json(json!({ "fish": whole_row(&fish) })).into_response())
}

/// `DELETE /economy/fish/{key}`: a row of the server. On a shipped species,
/// it brings the original back.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FishInPath { key }): Path<FishInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let (row, brings_back) = match find(db, &member, &data_id, &key).await? {
        Species::Created(row) => (row, false),
        Species::Shipped(_, Some(row)) => (row, true),
        Species::Shipped(_, None) => {
            let (status, why) = (StatusCode::FORBIDDEN, "x5_fish_default_delete");
            return Err(refused_by_bot(db, &member, status, why, &[]).await);
        }
    };
    Entity::delete_by_id(row.id).exec(db).await?;

    let action = if brings_back {
        "Restauration poisson RPG par défaut"
    } else {
        "Suppression poisson RPG"
    };
    written(&engine, &member, "Manuel", action, &row.name).await;
    Ok(Json(json!({ "success": true, "restoredDefault": brings_back })).into_response())
}
