//! `GET /economy/guilds`: the guilds the players founded, with who is in them
//! and what they built.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang};
use sea_orm::QueryTrait;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    discord::present_members::{Known, known_members},
    entities::{
        rpg_guild::{Column, Entity},
        rpg_guild_building as building, rpg_profile as player,
    },
    guild::{access::InGuild, language, network::data_server},
};

/// The buildings of the game (`rpgGuildBuildings.ts`), their names and what
/// they bring being texts of the bot.
const BUILDINGS: [(&str, &str); 5] = [
    ("market", "🏪"),
    ("forge", "⚒️"),
    ("tavern", "🍺"),
    ("barracks", "🏰"),
    ("vault", "🏦"),
];
/// How many times a building grows.
const TIERS: i32 = 3;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// How many members a guild may count.
fn capacity(level: i32) -> i32 {
    10 + level * 2
}

/// A building as the page shows it; `None` for one the game no longer has.
fn built(building_id: &str, level: i32, lang: Lang) -> Option<Value> {
    let (id, emoji) = BUILDINGS.iter().find(|(id, _)| *id == building_id)?;
    let effect = (level > 0).then(|| {
        let tier = Ord::min(level, TIERS);
        lang.get(&format!("bot.x5_gbuilding_{id}_effect_{tier}"))
    });
    Some(json!({
        "id": id,
        "name": lang.get(&format!("bot.x5_gbuilding_{id}_name")),
        "emoji": emoji,
        "level": level,
        "maxLevel": TIERS,
        "effect": effect,
    }))
}

/// `GET /economy/guilds`, the strongest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id.as_str()));
    let ids = || of_server().select_only().column(Column::Id).into_query();
    let guilds = of_server()
        .order_by_desc(Column::Level)
        .order_by_desc(Column::Xp)
        .all(db);
    let players = player::Entity::find()
        .select_only()
        .columns([
            player::Column::RpgGuildId,
            player::Column::UserId,
            player::Column::Level,
            player::Column::Xp,
        ])
        .filter(player::Column::RpgGuildId.in_subquery(ids()))
        .order_by_desc(player::Column::Level)
        .order_by_desc(player::Column::Xp)
        .into_tuple::<(Option<String>, String, i32, i32)>()
        .all(db);
    let buildings = building::Entity::find()
        .select_only()
        .columns([
            building::Column::RpgGuildId,
            building::Column::BuildingId,
            building::Column::Level,
        ])
        .filter(building::Column::RpgGuildId.in_subquery(ids()))
        .into_tuple::<(String, String, i32)>()
        .all(db);
    let (guilds, players, buildings) = tokio::try_join!(guilds, players, buildings)?;
    let lang = language::chosen(db, &member.guild_id).await;

    let user_ids: HashSet<&str> = guilds
        .iter()
        .map(|guild| guild.owner_id.as_str())
        .chain(players.iter().map(|(_, user_id, ..)| user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let name_of = |user_id: &str| {
        let shown = known.get(user_id).and_then(Known::shown_here);
        shown.map_or_else(|| format!("Utilisateur {user_id}"), str::to_string)
    };

    let mut members_of: HashMap<&str, Vec<Value>> = HashMap::new();
    for (guild, user_id, level, xp) in &players {
        let Some(guild) = guild else {
            continue;
        };
        members_of.entry(guild).or_default().push(json!({
            "userId": user_id,
            "level": level,
            "xp": xp,
            "displayName": name_of(user_id),
        }));
    }
    let mut buildings_of: HashMap<&str, Vec<Value>> = HashMap::new();
    for (guild, building_id, level) in &buildings {
        let shown = built(building_id, *level, lang);
        buildings_of.entry(guild).or_default().extend(shown);
    }
    let guilds: Vec<Value> = guilds
        .iter()
        .map(|guild| {
            let id = guild.id.as_str();
            json!({
                "id": guild.id,
                "name": guild.name,
                "description": guild.description,
                "emoji": guild.emoji,
                "ownerId": guild.owner_id,
                "level": guild.level,
                "xp": guild.xp,
                "treasury": guild.treasury,
                "createdAt": iso_date(&guild.created_at),
                "capacity": capacity(guild.level),
                "members": members_of.remove(id).unwrap_or_default(),
                "buildings": buildings_of.remove(id).unwrap_or_default(),
                "ownerName": name_of(&guild.owner_id),
            })
        })
        .collect();
    Ok(Json(json!({ "guilds": guilds })).into_response())
}
