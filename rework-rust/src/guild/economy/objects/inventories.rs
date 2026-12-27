//! `GET /economy/players/{user_id}/inventory`: what a player owns, what they
//! wear and how far each item was forged.
use runique::{prelude::*, translation::t};
use sea_orm::QueryTrait;

use super::items::{ShownItem, item_as_json};
use crate::{answer_of, enter, people::player_changes::SLOTS};
use base_web::response::Failure;
use entities_games::{
    rpg_inventory_item as owned, rpg_item, rpg_item_instance as copy, rpg_profile,
};
use guild_core::{access::InGuild, network::data_server};

/// The identifier of a player, and the item in each of the `SLOTS`.
type Player = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

#[derive(Deserialize)]
pub struct PlayerInPath {
    user_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedItem<'a> {
    pub item_id: &'a str,
    pub quantity: i32,
    pub item: ShownItem<'a>,
    pub equipped: bool,
    pub upgrade: i32,
    pub forged_copies: &'a [i32],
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

    let (profile_id, worn) = rpg_profile::Entity::find()
        .select_only()
        .column(rpg_profile::Column::Id)
        .columns(SLOTS)
        .filter(rpg_profile::Column::GuildId.eq(data_id))
        .filter(rpg_profile::Column::UserId.eq(user_id))
        .into_tuple::<Player>()
        .one(db)
        .await?
        .map(|(id, a, b, c, d, e)| (id, [a, b, c, d, e]))
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.rpg_profile_not_found")))?;

    let owned_lines = || {
        owned::Entity::find()
            .filter(owned::Column::RpgProfileId.eq(profile_id.as_str()))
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
        .filter(copy::Column::RpgProfileId.eq(profile_id.as_str()))
        .order_by_desc(copy::Column::Upgrade)
        .into_tuple::<(String, i32)>()
        .all(db);
    let (quantities, items, copies) = tokio::try_join!(quantities, items, copies)?;

    let quantities: HashMap<String, i32> = quantities.into_iter().collect();
    let mut forged: HashMap<String, Vec<i32>> = HashMap::new();
    for (item_id, upgrade) in copies {
        forged.entry(item_id).or_default().push(upgrade);
    }
    let inventory: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let quantity = quantities.get(&item.id)?;
            let forged_copies = forged.get(&item.id).map_or(&[][..], Vec::as_slice);
            Some(CarriedItem {
                item_id: &item.id,
                quantity: *quantity,
                item: item_as_json(item),
                equipped: worn.iter().flatten().any(|item_id| *item_id == item.id),
                upgrade: forged_copies.first().copied().unwrap_or(0),
                forged_copies,
            })
        })
        .collect();
    Ok(answer_of("inventory", inventory))
}
