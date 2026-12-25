//! `GET /economy/fish`: the species that are fished on a server, how many of
//! each were caught, and what filling the fish book gives.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_games::{
    rpg_fish, rpg_fish_book_reward as book_reward, rpg_fish_catch as fish_catch, rpg_title,
};
use guild_core::{access::InGuild, network::data_server};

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

/// A species of the server: its own, or a shipped one it changed.
fn of_server(
    row: &rpg_fish::Model,
    replaces_shipped: bool,
    caught: &HashMap<String, i64>,
) -> Value {
    json!({
        "id": row.id,
        "guildId": row.guild_id,
        "name": row.name,
        "emoji": row.emoji,
        "rarity": row.rarity,
        "value": row.value,
        "xp": row.xp,
        "enabled": row.enabled,
        "createdAt": iso_date(&row.created_at),
        "updatedAt": iso_date(&row.updated_at),
        "scope": "GUILD",
        "overridesDefault": replaces_shipped,
        "key": row.id,
        "caught": caught.get(&row.name).copied().unwrap_or(0),
    })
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
    let rewards = book_reward::Entity::find()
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
    let (rows, rewards, caught) = tokio::try_join!(rows, rewards, caught)?;
    let caught: HashMap<String, i64> = caught.into_iter().collect();

    let title_ids: Vec<&str> = rewards
        .iter()
        .filter_map(|reward| reward.title_id.as_deref())
        .collect();
    let titles: HashMap<String, String> = if title_ids.is_empty() {
        HashMap::new()
    } else {
        rpg_title::Entity::find()
            .select_only()
            .columns([rpg_title::Column::Id, rpg_title::Column::Name])
            .filter(rpg_title::Column::Id.is_in(title_ids))
            .into_tuple::<(String, String)>()
            .all(db)
            .await?
            .into_iter()
            .collect()
    };

    let mut species: Vec<(i8, Value)> = Vec::with_capacity(SHIPPED.len() + rows.len());
    for (name, emoji, rarity, value, xp) in SHIPPED {
        // With two rows of the same name, the latest one wins, as in the bot.
        let shown = match rows.iter().rev().find(|row| row.name == name) {
            Some(row) => (rank(&row.rarity), of_server(row, true, &caught)),
            None => (
                rank(rarity),
                json!({
                    "name": name,
                    "emoji": emoji,
                    "rarity": rarity,
                    "value": value,
                    "xp": xp,
                    "id": null,
                    "enabled": true,
                    "scope": "DEFAULT",
                    "overridesDefault": false,
                    "key": format!("default:{name}"),
                    "caught": caught.get(name).copied().unwrap_or(0),
                }),
            ),
        };
        species.push(shown);
    }
    for row in rows.iter().filter(|row| !is_shipped(&row.name)) {
        species.push((rank(&row.rarity), of_server(row, false, &caught)));
    }
    species.sort_by_key(|(rank, _)| *rank);
    let species: Vec<Value> = species.into_iter().map(|(_, fish)| fish).collect();

    let rewards: Vec<Value> = BOOK
        .iter()
        .map(
            |&(tier, coins, xp)| match rewards.iter().find(|reward| reward.tier == tier) {
                Some(reward) => json!({
                    "tier": tier,
                    "coinReward": reward.coin_reward,
                    "xpReward": reward.xp_reward,
                    "clanPoints": reward.clan_points,
                    "itemName": reward.item_name,
                    "roleId": reward.role_id,
                    "titleId": reward.title_id,
                    "custom": true,
                    "titleName": reward.title_id.as_ref().and_then(|id| titles.get(id)),
                }),
                None => json!({
                    "tier": tier,
                    "coinReward": coins,
                    "xpReward": xp,
                    "clanPoints": 0,
                    "itemName": null,
                    "roleId": null,
                    "titleId": null,
                    "custom": false,
                    "titleName": null,
                }),
            },
        )
        .collect();

    let weights: serde_json::Map<String, Value> = RARITIES
        .iter()
        .map(|&(rarity, weight)| (rarity.to_string(), json!(weight)))
        .collect();
    Ok(
        Json(json!({ "rarityWeights": weights, "species": species, "rewards": rewards }))
            .into_response(),
    )
}
