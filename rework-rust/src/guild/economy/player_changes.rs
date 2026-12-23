//! `PATCH /economy/players/{user_id}` and its `/inventory`: what the staff
//! corrects on a player, statistics and items.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, ExprTrait, TransactionTrait};
use sea_query::{Func, OnConflict};

use super::{enter, refused, refused_by_bot, reward_checks::items_of, written};
use crate::{
    common::{
        db::now, request::JsonBody, response::Failure, sent_values::number, whole_row::whole_row,
    },
    entities::{
        rpg_inventory_item as owned, rpg_item as item, rpg_item_instance as copy,
        rpg_profile::{ActiveModel, Column, Entity, Model},
    },
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
/// The most copies given at once.
const MOST_GIVEN: i32 = 999;

/// What the staff may set, and within which limits. A level starts at one:
/// at zero, a character would climb without end.
const STATISTICS: [(&str, Column, RangeInclusive<i32>); 11] = [
    ("balance", Column::Balance, 0..=1_000_000_000),
    ("level", Column::Level, 1..=1_000),
    ("xp", Column::Xp, 0..=100_000_000),
    ("health", Column::Health, 0..=1_000_000),
    ("maxHealth", Column::MaxHealth, 1..=1_000_000),
    ("energy", Column::Energy, 0..=2_100_000),
    ("attack", Column::Attack, 0..=100_000),
    ("defense", Column::Defense, 0..=100_000),
    ("speed", Column::Speed, 0..=100_000),
    ("statPoints", Column::StatPoints, 0..=100_000),
    ("skillPoints", Column::SkillPoints, 0..=100_000),
];

/// Where a player wears an item.
pub(super) const SLOTS: [Column; 5] = [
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

async fn find(db: &ADb, member: &InGuild, data_id: &str, user_id: &str) -> Result<Model, Failure> {
    let player = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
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
    let mut row = <ActiveModel as Default>::default();
    for (field, column, limits) in STATISTICS {
        let Some(sent) = body.get(field).filter(|sent| !sent.is_null()) else {
            continue;
        };
        let (least, most) = (*limits.start(), *limits.end());
        let value = sent.as_f64().filter(|value| {
            value.fract() == 0.0 && (f64::from(least)..=f64::from(most)).contains(value)
        });
        let Some(value) = value else {
            let (least, most) = (least.to_string(), most.to_string());
            let values = [
                ("field", field),
                ("min", least.as_str()),
                ("max", most.as_str()),
            ];
            let why = "x5_rpgplayeradm_stat_range";
            return Err(refused_by_bot(db, &member, WRONG, why, &values).await);
        };
        row.set(column, (value as i32).into());
    }
    if !row.is_changed() {
        return Err(refused_by_bot(db, &member, WRONG, "x5_nothing_to_edit", &[]).await);
    }

    let data_id = data_server(db, &member.guild_id).await;
    row.id = Unchanged(find(db, &member, &data_id, &user_id).await?.id);
    let player = row.update(db).await?;

    let details = format!(
        "Modifié joueur {user_id}. Solde: {}, Niveau: {}",
        player.balance, player.level
    );
    let action = "Modification profil RPG joueur";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "player": whole_row(&player) })).into_response())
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
    let item_id = body.get("itemId").and_then(Value::as_str);
    let Some(item_id) = item_id.filter(|id| !id.is_empty()) else {
        return Err(refused(WRONG, "api.game_item_missing"));
    };
    let sent = body.get("quantity").filter(|sent| !sent.is_null());
    let quantity = match sent {
        None => Some(1.0),
        sent => number(sent),
    };
    let quantity = quantity.filter(|quantity| {
        quantity.fract() == 0.0 && (1.0..=f64::from(MOST_GIVEN)).contains(quantity)
    });
    let Some(quantity) = quantity else {
        let most = MOST_GIVEN.to_string();
        let why = "x5_rpgplayeradm_quantity_range";
        return Err(refused_by_bot(db, &member, WRONG, why, &[("max", most.as_str())]).await);
    };
    let quantity = quantity as i32;

    let data_id = data_server(db, &member.guild_id).await;
    let player = find(db, &member, &data_id, &user_id).await?;
    // An item of another server can't be seen on this one.
    let name = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(item::Column::Id.eq(item_id))
        .filter(items_of(&data_id))
        .into_tuple::<String>()
        .one(db)
        .await?;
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
        rpg_profile_id: Set(player.id),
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
    written(&engine, &member, "Manuel", "Don objet RPG joueur", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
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
    let player = find(db, &member, &data_id, &user_id).await?;

    let transaction = db.begin().await?;
    // The game locks the player too before touching a bag: a purchase made at
    // the same moment waits.
    Entity::find_by_id(player.id.as_str())
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let line = owned::Entity::find()
        .filter(owned::Column::RpgProfileId.eq(player.id.as_str()))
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
    trim_copies(&transaction, &player.id, &item_id, left).await?;
    if left == 0 {
        for slot in SLOTS {
            Entity::update_many()
                .col_expr(slot, Expr::value(None::<String>))
                .col_expr(Column::UpdatedAt, Expr::value(now()))
                .filter(Column::Id.eq(player.id.as_str()))
                .filter(slot.eq(item_id.as_str()))
                .exec(&transaction)
                .await?;
        }
    }
    transaction.commit().await?;

    let name = item::Entity::find_by_id(item_id.as_str()).one(db).await?;
    let name = name.map(|item| item.name).unwrap_or_default();
    let details = format!("{taken} x {name} retiré(s) à {user_id}");
    let action = "Retrait objet RPG joueur";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "remaining": left })).into_response())
}
