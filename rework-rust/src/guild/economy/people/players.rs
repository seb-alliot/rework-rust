//! `GET /economy/players`: who plays on the server, what they wear and how
//! much they carry.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, QueryTrait};

use crate::enter;
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::people::present_members::{Known, known_members},
};
use entities_games::{
    rpg_guild, rpg_inventory_item as owned, rpg_item,
    rpg_profile::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// An item a player may wear: its identifier, name, emoji, attack and defense.
type Worn = (String, String, String, i32, i32);

#[derive(Serialize)]
pub struct PlayersAnswer {
    pub players: Vec<Value>,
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

/// `GET /economy/players`, in the order of the public ranking.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();

    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id));
    let players = of_server()
        .order_by_desc(Column::Level)
        .order_by_desc(Column::Xp)
        .all(db);
    let teams = rpg_guild::Entity::find()
        .filter(rpg_guild::Column::GuildId.eq(data_id))
        .all(db);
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
    let worn = |slot: &Option<String>| {
        let item = slot.as_deref().and_then(|item_id| items.get(item_id));
        item.copied()
    };

    let players: Vec<Value> = players
        .iter()
        .map(|player| {
            let who = known.get(&player.user_id);
            let unnamed = format!("Utilisateur {}", player.user_id);
            let account = who.and_then(Known::account_here).unwrap_or(&unnamed);
            let shown = who.and_then(Known::shown_here).unwrap_or(&unnamed);
            let team = player.rpg_guild_id.as_deref();
            let accessories: Vec<_> = [
                &player.accessory_id,
                &player.accessory2_id,
                &player.accessory3_id,
            ]
            .into_iter()
            .filter_map(worn)
            .map(|(_, name, emoji, ..)| WornAccessory { name, emoji })
            .collect();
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

            let mut line = whole_row(player);
            line["rpgGuild"] = json!(team.and_then(|team| teams.get(team)));
            line["username"] = json!(account);
            line["displayName"] = json!(shown);
            line["avatarUrl"] = json!(who.and_then(Known::picture_here));
            line["weapon"] = json!(weapon);
            line["armor"] = json!(armor);
            line["accessories"] = json!(accessories);
            line["bagSize"] = json!(carried.get(&player.id).copied().flatten().unwrap_or(0));
            line
        })
        .collect();
    Ok(Json(PlayersAnswer { players }).into_response())
}
