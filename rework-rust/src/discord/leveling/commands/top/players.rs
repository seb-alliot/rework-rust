//! Who the ten first are, and how high they climbed the tower.
use runique::prelude::*;
use runique::sea_orm::QueryTrait;
use sea_query::ExprTrait;

use super::Kind;
use base_database::data_server::data_server_of;
use entities_games::{
    rpg_inventory_item as carried,
    rpg_profile::{Column, Entity, Model},
    rpg_tower_config as tower, rpg_tower_profile as climber,
};

const SHOWN: u64 = 10;

pub(super) struct Player {
    pub user_id: String,
    pub level: i32,
    pub xp: i32,
    pub attack: i32,
    pub defense: i32,
    pub bosses: i32,
    /// What they are ranked by: coins, items, monsters or fish.
    pub count: i64,
}

impl Player {
    fn new(line: Model, count: i64) -> Self {
        Self {
            user_id: line.user_id,
            level: line.level,
            xp: line.xp,
            attack: line.attack,
            defense: line.defense,
            bosses: line.total_bosses_killed,
            count,
        }
    }
}

pub(super) async fn ten_first(db: &ADb, data_id: &str, kind: Kind) -> Result<Vec<Player>, DbErr> {
    let players = match kind {
        Kind::Items => return by_items(db, data_id).await,
        Kind::Coins => search!(Entity => GuildId eq data_id, desc Balance),
        Kind::Rpg => search!(Entity => GuildId eq data_id, desc Level, desc Xp),
        Kind::Monsters => search!(Entity =>
            GuildId eq data_id, TotalMonstersKilled gt 0, desc TotalMonstersKilled),
        Kind::Fish => search!(Entity =>
            GuildId eq data_id, TotalFishCaught gt 0, desc TotalFishCaught),
    };
    let lines = players.limit(SHOWN).all(db).await?;
    let players = lines.into_iter().map(|line| {
        let count = match kind {
            Kind::Coins => line.balance,
            Kind::Monsters => line.total_monsters_killed,
            Kind::Fish => line.total_fish_caught,
            Kind::Rpg | Kind::Items => 0,
        };
        Player::new(line, i64::from(count))
    });
    Ok(players.collect())
}

async fn by_items(db: &ADb, data_id: &str) -> Result<Vec<Player>, DbErr> {
    let of_server = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_query();
    let quantity = carried::Column::Quantity;
    let most = carried::Entity::find()
        .select_only()
        .column(carried::Column::RpgProfileId)
        .column_as(quantity.sum(), "carried")
        .filter(carried::Column::RpgProfileId.in_subquery(of_server))
        .group_by(carried::Column::RpgProfileId)
        .having(quantity.sum().gt(0))
        .order_by_desc(quantity.sum())
        .limit(SHOWN)
        .into_tuple::<(String, Option<i64>)>()
        .all(db)
        .await?;

    let ids: Vec<&str> = most.iter().map(|(id, _)| id.as_str()).collect();
    let lines = search!(Entity => Id in (ids)).all(db).await?;
    let mut lines: HashMap<String, Model> = lines
        .into_iter()
        .map(|line| (line.id.clone(), line))
        .collect();
    let players = most.into_iter().filter_map(|(id, count)| {
        let line = lines.remove(&id)?;
        Some(Player::new(line, count.unwrap_or(0)))
    });
    Ok(players.collect())
}

/// The highest floor of each of `players`, by member; `None` where the tower is closed.
pub(super) async fn tower_floors(
    db: &ADb,
    guild_id: &str,
    players: &[Player],
) -> Result<Option<HashMap<String, i32>>, DbErr> {
    let tower_id = data_server_of(db, guild_id, tower::Entity).await;
    let open = search!(tower::Entity => GuildId eq tower_id, Enabled eq true);
    if open.count(db).await? == 0 {
        return Ok(None);
    }
    let climbers_id = data_server_of(db, guild_id, climber::Entity).await;
    let user_ids: Vec<&str> = players
        .iter()
        .map(|player| player.user_id.as_str())
        .collect();
    let floors = search!(climber::Entity => GuildId eq climbers_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([climber::Column::UserId, climber::Column::BestFloorAllTime])
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?;
    Ok(Some(floors.into_iter().collect()))
}
