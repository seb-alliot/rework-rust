//! `GET /economy/guilds`: the guilds the players founded, with who is in them
//! and what they built.
use runique::prelude::Serialize;
use runique::sea_orm::QueryTrait;
use runique::{
    prelude::*,
    translation::{Lang, tf},
};
use std::borrow::Cow;

use crate::enter;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_guild::{Column, Entity},
    rpg_guild_building as building, rpg_profile as player,
};
use guild_core::{access::InGuild, language, network::data_server_of};

/// The buildings of the game (`rpgGuildBuildings.ts`), their names and what
/// they bring being texts of the bot.
pub const BUILDINGS: [(&str, &str); 5] = [
    ("market", "🏪"),
    ("forge", "⚒️"),
    ("tavern", "🍺"),
    ("barracks", "🏰"),
    ("vault", "🏦"),
];
/// How many times a building grows.
pub const TIERS: i32 = 3;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// How many members a guild may count.
pub fn capacity(level: i32) -> i32 {
    10 + level * 2
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGuildPerk<'a> {
    pub id: &'a str,
    pub name: Cow<'a, str>,
    pub emoji: &'a str,
    pub level: i32,
    pub max_level: i32,
    pub effect: Option<Cow<'a, str>>,
}

/// A building as the page shows it; `None` for one the game no longer has.
fn built(building_id: &str, level: i32, lang: Lang) -> Option<ShownGuildPerk<'_>> {
    let (id, emoji) = BUILDINGS.iter().find(|(id, _)| *id == building_id)?;
    let effect = (level > 0).then(|| {
        let tier = Ord::min(level, TIERS);
        lang.get(&format!("bot.x5_gbuilding_{id}_effect_{tier}"))
    });
    Some(ShownGuildPerk {
        id,
        name: lang.get(&format!("bot.x5_gbuilding_{id}_name")),
        emoji,
        level,
        max_level: TIERS,
        effect,
    })
}

#[derive(Serialize)]
pub struct GuildsAnswer<'a> {
    pub guilds: Vec<ListedGuild<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedGuild<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub emoji: &'a str,
    pub owner_id: &'a str,
    pub level: i32,
    pub xp: i32,
    pub treasury: i32,
    pub created_at: String,
    pub capacity: i32,
    pub members: Vec<ListedTeammate<'a>>,
    pub buildings: Vec<ShownGuildPerk<'a>>,
    pub owner_name: Cow<'a, str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTeammate<'a> {
    pub user_id: &'a str,
    pub level: i32,
    pub xp: i32,
    pub display_name: Cow<'a, str>,
}

/// `GET /economy/guilds`, the strongest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let of_server = || search!(Entity => GuildId eq data_id.as_str()).into_select();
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
    let (read, lang) = tokio::join!(
        async { tokio::try_join!(guilds, players, buildings) },
        language::chosen(db, &member.guild_id),
    );
    let (guilds, players, buildings) = read?;

    let user_ids: HashSet<&str> = guilds
        .iter()
        .map(|guild| guild.owner_id.as_str())
        .chain(players.iter().map(|(_, user_id, ..)| user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let name_of = |user_id: &str| {
        let shown = known.get(user_id).and_then(Known::shown_here);
        shown.map_or_else(|| tf("api.unnamed_user", &[user_id]).into(), Cow::Borrowed)
    };

    let mut members_of: HashMap<&str, Vec<ListedTeammate<'_>>> = HashMap::new();
    for (guild, user_id, level, xp) in &players {
        let Some(guild) = guild else {
            continue;
        };
        members_of.entry(guild).or_default().push(ListedTeammate {
            user_id,
            level: *level,
            xp: *xp,
            display_name: name_of(user_id),
        });
    }
    let mut buildings_of: HashMap<&str, Vec<_>> = HashMap::new();
    for (guild, building_id, level) in &buildings {
        let shown = built(building_id, *level, lang);
        buildings_of.entry(guild).or_default().extend(shown);
    }
    let guilds: Vec<_> = guilds
        .iter()
        .map(|guild| {
            let id = guild.id.as_str();
            ListedGuild {
                id: &guild.id,
                name: &guild.name,
                description: guild.description.as_deref(),
                emoji: &guild.emoji,
                owner_id: &guild.owner_id,
                level: guild.level,
                xp: guild.xp,
                treasury: guild.treasury,
                created_at: iso_date(&guild.created_at),
                capacity: capacity(guild.level),
                members: members_of.remove(id).unwrap_or_default(),
                buildings: buildings_of.remove(id).unwrap_or_default(),
                owner_name: name_of(&guild.owner_id),
            }
        })
        .collect();
    Ok(Json(GuildsAnswer { guilds }).into_response())
}
