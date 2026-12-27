//! `GET /economy/fish`: the species that are fished on a server, how many of
//! each were caught, and what filling the fish book gives.
use std::{borrow::Cow, collections::BTreeMap};

use crate::enter;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_fish, rpg_fish_book_reward as book_reward, rpg_fish_catch as fish_catch, rpg_title,
};
use guild_core::{access::InGuild, network::data_server};
use runique::prelude::*;
use sea_orm::QueryTrait;

/// The rarities, the most common first, and the weight of each when a fish
/// bites.
pub(crate) const RARITIES: [(&str, u8); 5] = [
    ("COMMON", 60),
    ("UNCOMMON", 25),
    ("RARE", 10),
    ("EPIC", 4),
    ("LEGENDARY", 1),
];

/// The species the game ships with: name, emoji, rarity, value and XP.
pub(crate) const SHIPPED: [(&str, &str, &str, u16, u8); 13] = [
    ("Sardine", "🐟", "COMMON", 5, 5),
    ("Truite", "🐟", "COMMON", 8, 5),
    ("Maquereau", "🐟", "COMMON", 6, 5),
    ("Perche", "🐟", "COMMON", 7, 5),
    ("Saumon", "🐠", "UNCOMMON", 15, 8),
    ("Thon", "🐠", "UNCOMMON", 20, 8),
    ("Espadon", "🐠", "UNCOMMON", 18, 10),
    ("Poisson-Lune", "🌙", "RARE", 40, 15),
    ("Barracuda", "🦈", "RARE", 50, 15),
    ("Coelacanthe", "🐡", "EPIC", 100, 25),
    ("Poisson d'Or", "✨", "EPIC", 120, 30),
    ("Léviathan Miniature", "🐋", "LEGENDARY", 300, 60),
    ("Kraken Bébé", "🦑", "LEGENDARY", 500, 80),
];

/// The steps of the fish book and what each gives when the server set
/// nothing: coins and XP.
pub(crate) const BOOK: [(&str, u16, u16); 6] = [
    ("COMMON", 100, 50),
    ("UNCOMMON", 250, 100),
    ("RARE", 500, 200),
    ("EPIC", 1000, 400),
    ("LEGENDARY", 2500, 800),
    ("COMPLETE", 5000, 1500),
];

pub(crate) fn is_shipped(name: &str) -> bool {
    SHIPPED.iter().any(|(shipped, ..)| *shipped == name)
}

/// Where a rarity stands; an unknown one comes first, as in the bot.
fn rank(rarity: &str) -> i8 {
    RARITIES
        .iter()
        .position(|(known, _)| *known == rarity)
        .map_or(-1, |rank| rank as i8)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FishAnswer<'a> {
    pub rarity_weights: BTreeMap<&'static str, u8>,
    pub species: Vec<ShownFish<'a>>,
    pub rewards: Vec<ShownBookReward<'a>>,
}

/// A shipped species belongs to no server: the page is told neither of one, nor of dates.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFish<'a> {
    pub id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<&'a str>,
    pub name: &'a str,
    pub emoji: &'a str,
    pub rarity: &'a str,
    pub value: i32,
    pub xp: i32,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    pub scope: &'static str,
    pub overrides_default: bool,
    pub key: Cow<'a, str>,
    pub caught: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBookReward<'a> {
    pub tier: &'static str,
    pub coin_reward: i32,
    pub xp_reward: i32,
    pub clan_points: i32,
    pub item_name: Option<&'a str>,
    pub role_id: Option<&'a str>,
    pub title_id: Option<&'a str>,
    pub custom: bool,
    pub title_name: Option<&'a str>,
}

/// A species of the server: its own, or a shipped one it changed.
fn of_server(row: &rpg_fish::Model, replaces_shipped: bool, caught: i64) -> ShownFish<'_> {
    ShownFish {
        id: Some(&row.id),
        guild_id: Some(&row.guild_id),
        name: &row.name,
        emoji: &row.emoji,
        rarity: &row.rarity,
        value: row.value,
        xp: row.xp,
        enabled: row.enabled,
        created_at: Some(iso_date(&row.created_at)),
        updated_at: Some(iso_date(&row.updated_at)),
        scope: "GUILD",
        overrides_default: replaces_shipped,
        key: Cow::Borrowed(&row.id),
        caught,
    }
}

/// The species that are fished: the shipped ones, then those the server created.
fn species<'a>(rows: &'a [rpg_fish::Model], caught: &HashMap<String, i64>) -> Vec<ShownFish<'a>> {
    let caught = |name: &str| caught.get(name).copied().unwrap_or(0);
    let mut species: Vec<ShownFish<'_>> = Vec::with_capacity(SHIPPED.len() + rows.len());
    for (name, emoji, rarity, value, xp) in SHIPPED {
        // With two rows of the same name, the latest one wins, as in the bot.
        species.push(match rows.iter().rev().find(|row| row.name == name) {
            Some(row) => of_server(row, true, caught(name)),
            None => ShownFish {
                id: None,
                guild_id: None,
                name,
                emoji,
                rarity,
                value: i32::from(value),
                xp: i32::from(xp),
                enabled: true,
                created_at: None,
                updated_at: None,
                scope: "DEFAULT",
                overrides_default: false,
                key: Cow::Owned(format!("default:{name}")),
                caught: caught(name),
            },
        });
    }
    let created = rows.iter().filter(|row| !is_shipped(&row.name));
    species.extend(created.map(|row| of_server(row, false, caught(&row.name))));
    species.sort_by_key(|fish| rank(fish.rarity));
    species
}

/// What each step of the fish book gives, the usual reward where the server set none.
fn rewards<'a>(
    rows: &'a [book_reward::Model],
    titles: &'a HashMap<String, String>,
) -> Vec<ShownBookReward<'a>> {
    let steps = BOOK.iter().map(|&(tier, coins, xp)| {
        let Some(reward) = rows.iter().find(|reward| reward.tier == tier) else {
            return ShownBookReward {
                tier,
                coin_reward: i32::from(coins),
                xp_reward: i32::from(xp),
                clan_points: 0,
                item_name: None,
                role_id: None,
                title_id: None,
                custom: false,
                title_name: None,
            };
        };
        let title_id = reward.title_id.as_deref();
        ShownBookReward {
            tier,
            coin_reward: reward.coin_reward,
            xp_reward: reward.xp_reward,
            clan_points: reward.clan_points,
            item_name: reward.item_name.as_deref(),
            role_id: reward.role_id.as_deref(),
            title_id,
            custom: true,
            title_name: title_id.and_then(|id| titles.get(id)).map(String::as_str),
        }
    });
    steps.collect()
}

/// `GET /economy/fish`: `{ rarityWeights, species, rewards }`. The species go
/// by rarity: the shipped ones, then those the server created, the oldest
/// first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let rows = rpg_fish::Entity::find()
        .filter(rpg_fish::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(rpg_fish::Column::CreatedAt)
        .all(db);
    let given = book_reward::Entity::find()
        .filter(book_reward::Column::GuildId.eq(data_id.as_str()))
        .all(db);
    let caught = fish_catch::Entity::find()
        .select_only()
        .column(fish_catch::Column::FishName)
        .column_as(fish_catch::Column::Id.count(), "caught")
        .filter(fish_catch::Column::GuildId.eq(data_id.as_str()))
        .group_by(fish_catch::Column::FishName)
        .into_tuple::<(String, i64)>()
        .all(db);
    let title_ids = book_reward::Entity::find()
        .select_only()
        .column(book_reward::Column::TitleId)
        .filter(book_reward::Column::GuildId.eq(data_id.as_str()))
        .filter(book_reward::Column::TitleId.is_not_null())
        .into_query();
    let titles = rpg_title::Entity::find()
        .select_only()
        .columns([rpg_title::Column::Id, rpg_title::Column::Name])
        .filter(rpg_title::Column::Id.in_subquery(title_ids))
        .into_tuple::<(String, String)>()
        .all(db);
    let (rows, given, caught, titles) = tokio::try_join!(rows, given, caught, titles)?;
    let caught: HashMap<String, i64> = caught.into_iter().collect();
    let titles: HashMap<String, String> = titles.into_iter().collect();
    Ok(Json(FishAnswer {
        rarity_weights: BTreeMap::from(RARITIES),
        species: species(&rows, &caught),
        rewards: rewards(&given, &titles),
    })
    .into_response())
}
