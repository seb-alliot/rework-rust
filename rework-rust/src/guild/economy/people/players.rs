//! `GET /economy/players`: who plays on the server, what they wear and how
//! much they carry.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::sea_orm::{Condition, QueryTrait};
use runique::{prelude::*, translation::tf};
use std::borrow::Cow;

use crate::{WithRow, enter};
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use entities_games::{
    rpg_guild, rpg_inventory_item as owned, rpg_item,
    rpg_profile::{Column, Entity, Model},
};
use guild_core::{access::InGuild, network::data_server_of};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// An item a player may wear: its identifier, name, emoji, attack and defense.
type Worn = (String, String, String, i32, i32);

#[derive(Serialize)]
pub struct PlayersAnswer<'a> {
    pub players: Vec<WithRow<ShownPlayer<'a>>>,
}

/// What the page shows of a player besides their columns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPlayer<'a> {
    pub rpg_guild: Option<&'a Value>,
    pub username: Cow<'a, str>,
    pub display_name: Cow<'a, str>,
    pub avatar_url: Option<&'a str>,
    pub weapon: Option<WornWeapon<'a>>,
    pub armor: Option<WornArmor<'a>>,
    pub accessories: Vec<WornAccessory<'a>>,
    pub bag_size: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WornArmor<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
    pub def_bonus: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WornWeapon<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
    pub atk_bonus: i32,
}

#[derive(Serialize)]
pub struct WornAccessory<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
}

/// The weapon, the armor and the accessories of a player.
fn worn_by<'a>(
    player: &Model,
    items: &HashMap<&str, &'a Worn>,
) -> (
    Option<WornWeapon<'a>>,
    Option<WornArmor<'a>>,
    Vec<WornAccessory<'a>>,
) {
    let worn = |slot: &Option<String>| items.get(slot.as_deref()?).copied();
    let weapon = worn(&player.weapon_id).map(|(_, name, emoji, attack, _)| WornWeapon {
        name,
        emoji,
        atk_bonus: *attack,
    });
    let armor = worn(&player.armor_id).map(|(_, name, emoji, _, defense)| WornArmor {
        name,
        emoji,
        def_bonus: *defense,
    });
    let accessories = [
        &player.accessory_id,
        &player.accessory2_id,
        &player.accessory3_id,
    ];
    let accessories = accessories.into_iter().filter_map(worn);
    let accessories = accessories.map(|(_, name, emoji, ..)| WornAccessory { name, emoji });
    (weapon, armor, accessories.collect())
}

/// `GET /economy/players`, in the order of the public ranking.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let data_id = data_id.as_str();

    let of_server = || search!(Entity => GuildId eq data_id).into_select();
    let players = of_server()
        .order_by_desc(Column::Level)
        .order_by_desc(Column::Xp)
        .all(db);
    let teams = search!(rpg_guild::Entity => GuildId eq data_id).all(db);
    let items = rpg_item::Entity::find()
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
            rpg_item::Column::AtkBonus,
            rpg_item::Column::DefBonus,
        ])
        .filter(
            Condition::any()
                .add(rpg_item::Column::GuildId.is_null())
                .add(rpg_item::Column::GuildId.eq(data_id)),
        )
        .into_tuple::<Worn>()
        .all(db);
    let profile_ids = of_server().select_only().column(Column::Id).into_query();
    let carried = owned::Entity::find()
        .select_only()
        .column(owned::Column::RpgProfileId)
        .column_as(owned::Column::Quantity.sum(), "carried")
        .filter(owned::Column::RpgProfileId.in_subquery(profile_ids))
        .filter(owned::Column::Quantity.gt(0))
        .group_by(owned::Column::RpgProfileId)
        .into_tuple::<(String, Option<i64>)>()
        .all(db);
    let (players, teams, items, carried) = tokio::try_join!(players, teams, items, carried)?;

    let user_ids: Vec<&str> = players
        .iter()
        .map(|player| player.user_id.as_str())
        .collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;

    let teams: HashMap<&str, Value> = teams
        .iter()
        .map(|team| (team.id.as_str(), whole_row(team)))
        .collect();
    let items: HashMap<&str, &Worn> = items.iter().map(|item| (item.0.as_str(), item)).collect();
    let carried: HashMap<String, Option<i64>> = carried.into_iter().collect();

    let players = players
        .iter()
        .map(|player| {
            let who = known.get(&player.user_id);
            let unnamed = || tf("api.unnamed_user", &[&player.user_id]).into();
            let team = player.rpg_guild_id.as_deref();
            let (weapon, armor, accessories) = worn_by(player, &items);
            WithRow {
                row: whole_row(player),
                more: ShownPlayer {
                    rpg_guild: team.and_then(|team| teams.get(team)),
                    username: who
                        .and_then(Known::account_here)
                        .map_or_else(unnamed, Cow::Borrowed),
                    display_name: who
                        .and_then(Known::shown_here)
                        .map_or_else(unnamed, Cow::Borrowed),
                    avatar_url: who.and_then(Known::picture_here),
                    weapon,
                    armor,
                    accessories,
                    bag_size: carried.get(&player.id).copied().flatten().unwrap_or(0),
                },
            }
        })
        .collect();
    Ok(Json(PlayersAnswer { players }).into_response())
}
