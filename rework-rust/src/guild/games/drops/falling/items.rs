//! The items a drop may give.
use runique::{prelude::*, sea_orm::Condition};

use super::running_modules;
use base_database::server_part::ServerPart;
use entities_games::{drop, economy_config, rpg_item};
use guild_progression::clans::ServerClans;

pub(super) struct Item {
    pub id: String,
    pub label: String,
}

impl Item {
    fn new(id: String, emoji: &str, name: &str) -> Self {
        Self {
            id,
            label: format!("{emoji} {name}"),
        }
    }
}

/// Those of `item_ids` a member would really get something from: they still exist, are of
/// the server or shipped with the game, and the module that pays what they hold runs.
/// `data_id` is the server whose items are used.
pub(super) async fn worth_giving(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    item_ids: &[&str],
) -> Result<Vec<Item>, DbErr> {
    let settings = economy_config::Entity::find_by_id(data_id).one(db).await?;
    // Without the game, there is no bag to put anything in.
    let Some(settings) = settings.filter(|settings| settings.enabled && settings.rpg_enabled)
    else {
        return Ok(Vec::new());
    };
    let of_server = Condition::any()
        .add(rpg_item::Column::GuildId.is_null())
        .add(rpg_item::Column::GuildId.eq(data_id));
    let items = rpg_item::Entity::find()
        .filter(rpg_item::Column::Id.is_in(item_ids.iter().copied()))
        .filter(of_server);
    let (items, modules, clans) = tokio::try_join!(
        items.all(db),
        running_modules(db, guild_id),
        ServerClans::of_server(db, guild_id),
    )?;

    let gives_xp = modules.contains("leveling");
    let feeds_clans =
        modules.contains("clans") && clans.is_some_and(|clans| clans.clan_points_from_rpg);
    let has_raids = modules.contains("economy") && settings.raid_enabled;
    let worth = items.into_iter().filter(|item| {
        (item.level_xp_reward <= 0 || gives_xp)
            && (item.clan_points_reward <= 0 || feeds_clans)
            && (item.raid_assault_bonus <= 0 || has_raids)
    });
    Ok(worth
        .map(|item| Item::new(item.id, &item.emoji, &item.name))
        .collect())
}

/// How the item of the drop is named; `None` without one, or once it is gone.
pub(super) async fn label_of(db: &ADb, drop: &drop::Model) -> Result<Option<String>, DbErr> {
    let Some(item_id) = drop.item_id.as_deref() else {
        return Ok(None);
    };
    let item = rpg_item::Entity::find_by_id(item_id).one(db).await?;
    Ok(item.map(|item| Item::new(item.id, &item.emoji, &item.name).label))
}
