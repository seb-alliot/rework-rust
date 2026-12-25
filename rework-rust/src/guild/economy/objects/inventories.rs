//! `GET /economy/players/{user_id}/inventory`: what a player owns, what they
//! wear and how far each item was forged.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::QueryTrait;

use super::items;
use crate::enter;
use base::common::web::response::Failure;
use entities_games::{
    rpg_inventory_item as owned, rpg_item, rpg_item_instance as copy, rpg_profile,
};
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct PlayerInPath {
    user_id: String,
}

/// `GET /economy/players/{user_id}/inventory`, by the name of the items. A
/// line left at zero by an old concurrent write is hidden.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PlayerInPath { user_id }): Path<PlayerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let player = rpg_profile::Entity::find()
        .filter(rpg_profile::Column::GuildId.eq(data_id))
        .filter(rpg_profile::Column::UserId.eq(user_id))
        .one(db)
        .await?
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.rpg_profile_not_found")))?;

    let owned_lines = || {
        owned::Entity::find()
            .filter(owned::Column::RpgProfileId.eq(player.id.as_str()))
            .filter(owned::Column::Quantity.gt(0))
    };
    let owned_item_ids = owned_lines()
        .select_only()
        .column(owned::Column::ItemId)
        .into_query();
    let quantities = owned_lines()
        .select_only()
        .columns([owned::Column::ItemId, owned::Column::Quantity])
        .into_tuple::<(String, i32)>()
        .all(db);
    let items = rpg_item::Entity::find()
        .filter(rpg_item::Column::Id.in_subquery(owned_item_ids))
        .order_by_asc(rpg_item::Column::Name)
        .all(db);
    // The most forged copy of an item first.
    let copies = copy::Entity::find()
        .select_only()
        .columns([copy::Column::ItemId, copy::Column::Upgrade])
        .filter(copy::Column::RpgProfileId.eq(player.id.as_str()))
        .order_by_desc(copy::Column::Upgrade)
        .into_tuple::<(String, i32)>()
        .all(db);
    let (quantities, items, copies) = tokio::try_join!(quantities, items, copies)?;

    let quantities: HashMap<String, i32> = quantities.into_iter().collect();
    let mut forged: HashMap<String, Vec<i32>> = HashMap::new();
    for (item_id, upgrade) in copies {
        forged.entry(item_id).or_default().push(upgrade);
    }
    let worn = [
        &player.weapon_id,
        &player.armor_id,
        &player.accessory_id,
        &player.accessory2_id,
        &player.accessory3_id,
    ];

    let inventory: Vec<Value> = items
        .iter()
        .filter_map(|item| {
            let quantity = quantities.get(&item.id)?;
            let forged_copies = forged.get(&item.id).map_or(&[][..], Vec::as_slice);
            Some(json!({
                "itemId": item.id,
                "quantity": quantity,
                "item": items::item_as_json(item),
                "equipped": worn.iter().any(|slot| slot.as_deref() == Some(item.id.as_str())),
                "upgrade": forged_copies.first().copied().unwrap_or(0),
                "forgedCopies": forged_copies,
            }))
        })
        .collect();
    Ok(Json(json!({ "inventory": inventory })).into_response())
}
