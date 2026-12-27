//! `PATCH /economy/players/{user_id}` and its `/inventory`: what the staff
//! corrects on a player, statistics and items.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, ExprTrait, TransactionTrait};
use sea_query::{Func, OnConflict};

use crate::{
    answer_of, enter,
    formulaires::{GivenItem, PlayerStatistics},
    many_rows::unequipped,
    record_write, refused, refused_by_bot, refused_by_form,
    rewards::reward_checks::items_of,
};
use base_database::{db::read_column, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_games::{
    rpg_inventory_item as owned, rpg_item as item, rpg_item_instance as copy,
    rpg_profile::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
/// Where a player wears an item.
pub(crate) const SLOTS: [Column; 5] = [
    Column::WeaponId,
    Column::ArmorId,
    Column::AccessoryId,
    Column::Accessory2Id,
    Column::Accessory3Id,
];

#[derive(Deserialize)]
pub struct PlayerInPath {
    user_id: String,
}

#[derive(Deserialize)]
pub struct ItemInPath {
    user_id: String,
    item_id: String,
}

#[derive(Deserialize)]
pub struct Removed {
    quantity: Option<String>,
}

/// The character `user_id` plays on the server.
async fn find(db: &ADb, member: &InGuild, data_id: &str, user_id: &str) -> Result<String, Failure> {
    let player = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    match player {
        Some(player) => Ok(player),
        None => {
            let why = "x5_rpgplayeradm_profile_missing";
            Err(refused_by_bot(db, member, StatusCode::NOT_FOUND, why, &[]).await)
        }
    }
}

/// `PATCH /economy/players/{user_id}`: a field left out, or `null`, stays as
/// it is.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PlayerInPath { user_id }): Path<PlayerInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if Value::is_null(&body) {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let mut row = match PlayerStatistics::read(&body) {
        Ok(row) => row,
        Err(refusal) => return Err(refused_by_form(db, &member, &refusal).await),
    };
    if !row.is_changed() {
        return Err(refused_by_bot(db, &member, WRONG, "x5_nothing_to_edit", &[]).await);
    }

    let data_id = data_server(db, &member.guild_id).await;
    row.id = Unchanged(find(db, &member, &data_id, &user_id).await?);
    let player = row.update(db).await?;

    let details = format!(
        "Modifié joueur {user_id}. Solde: {}, Niveau: {}",
        player.balance, player.level
    );
    let action = "Modification profil RPG joueur";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("player", whole_row(&player)))
}

/// `POST /economy/players/{user_id}/inventory`: `{ itemId, quantity }`.
pub async fn give(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PlayerInPath { user_id }): Path<PlayerInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let item_id = GivenItem::item_in(&body)?;
    let quantity = match GivenItem::quantity_in(&body) {
        Ok(quantity) => quantity,
        Err(refusal) => return Err(refused_by_form(db, &member, &refusal).await),
    };

    let data_id = data_server(db, &member.guild_id).await;
    // An item of another server can't be seen on this one.
    let name = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(item::Column::Id.eq(item_id))
        .filter(items_of(&data_id))
        .into_tuple::<String>()
        .one(db);
    let (profile_id, name) = tokio::join!(find(db, &member, &data_id, &user_id), name);
    let (profile_id, name) = (profile_id?, name?);
    let Some(name) = name else {
        let why = "x5_rpgplayeradm_item_not_found";
        return Err(refused_by_bot(db, &member, StatusCode::NOT_FOUND, why, &[]).await);
    };

    // An old line below zero starts again from zero: what is given would only
    // fill the hole.
    let held = Expr::col((owned::Entity, owned::Column::Quantity));
    let held = Func::greatest([held, Expr::val(0)]);
    owned::Entity::insert(owned::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        rpg_profile_id: Set(profile_id),
        item_id: Set(item_id.to_string()),
        quantity: Set(quantity),
    })
    .on_conflict(
        OnConflict::columns([owned::Column::RpgProfileId, owned::Column::ItemId])
            .value(owned::Column::Quantity, Expr::expr(held).add(quantity))
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;

    let details = format!("{quantity} x {name} donné(s) à {user_id}");
    record_write(&engine, &member, "Manuel", "Don objet RPG joueur", &details).await;
    Ok(answer_of("success", true))
}

/// Removes the forged copies the pile no longer holds: the least forged
/// first, the one worn last.
async fn trim_copies(
    db: &impl ConnectionTrait,
    profile_id: &str,
    item_id: &str,
    left: i32,
) -> Result<(), DbErr> {
    let copies: Vec<String> = copy::Entity::find()
        .select_only()
        .column(copy::Column::Id)
        .filter(copy::Column::RpgProfileId.eq(profile_id))
        .filter(copy::Column::ItemId.eq(item_id))
        .order_by_asc(copy::Column::Equipped)
        .order_by_asc(copy::Column::Upgrade)
        .order_by_asc(copy::Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    let surplus = copies.len().saturating_sub(Ord::max(left, 0) as usize);
    if surplus > 0 {
        copy::Entity::delete_many()
            .filter(copy::Column::Id.is_in(copies.into_iter().take(surplus)))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// `DELETE /economy/players/{user_id}/inventory/{item_id}?quantity=`: takes
/// copies back, the plain ones first. Without any left, the item is taken off
/// too.
pub async fn take(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ItemInPath { user_id, item_id }): Path<ItemInPath>,
    Query(Removed { quantity }): Query<Removed>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let asked = quantity.map_or(json!(1), Value::from);
    let asked = number(Some(&asked)).filter(|count| count.fract() == 0.0 && *count >= 1.0);
    let Some(asked) = asked else {
        let why = "x5_rpgplayeradm_quantity_invalid";
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    };
    let data_id = data_server(db, &member.guild_id).await;
    let profile_id = find(db, &member, &data_id, &user_id).await?;
    let transaction = db.begin().await?;
    // The game locks the player too before touching a bag: a purchase made at
    // the same moment waits.
    Entity::find_by_id(profile_id.as_str())
        .select_only()
        .column(Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let line = owned::Entity::find()
        .filter(owned::Column::RpgProfileId.eq(profile_id.as_str()))
        .filter(owned::Column::ItemId.eq(item_id.as_str()))
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(line) = line.filter(|line| line.quantity > 0) else {
        let why = "x5_rpgplayeradm_item_not_owned";
        return Err(refused_by_bot(db, &member, StatusCode::NOT_FOUND, why, &[]).await);
    };
    let taken = asked.min(f64::from(line.quantity)) as i32;
    let left = line.quantity - taken;
    if left > 0 {
        let row = owned::ActiveModel {
            id: Unchanged(line.id),
            quantity: Set(left),
            ..Default::default()
        };
        row.update(&transaction).await?;
    } else {
        owned::Entity::delete_by_id(line.id)
            .exec(&transaction)
            .await?;
    }
    trim_copies(&transaction, &profile_id, &item_id, left).await?;
    if left == 0 {
        unequipped(|slot| slot.eq(item_id.as_str()))
            .filter(Column::Id.eq(profile_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let item = (item::Column::Id, item_id.as_str());
    let name = read_column::<item::Entity, String>(db, item::Column::Name, item).await?;
    let name = name.unwrap_or_default();
    let details = format!("{taken} x {name} retiré(s) à {user_id}");
    let action = "Retrait objet RPG joueur";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "remaining": left })).into_response())
}
