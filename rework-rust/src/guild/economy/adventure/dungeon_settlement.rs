//! Paying the games under way in a dungeon about to go: its rows take the
//! games with them, and what the players had already won
//! (`deleteGuildDungeon` in `rpgDungeonService.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::{ActiveValue::Unchanged, Condition, ExprTrait};
use sea_query::{Alias, Func, OnConflict};

use crate::{game_settings::rules, many_rows::update_each};
use base_database::db::now;
use entities_games::{
    economy_config, rpg_dungeon as dungeon, rpg_dungeon_run as run, rpg_inventory_item as owned,
    rpg_item as item,
    rpg_profile::{self as player, Column},
};
use guild_progression::worth::Belongings;
use guild_rpg::characters::levels::{
    Growth, HEALTH_PER_LEVEL, SKILL_POINTS_PER_LEVEL, STAT_PER_LEVEL, growth,
};

const ACTIVE: &str = "ACTIVE";

/// What the settlement writes on a character.
const PAID: [Column; 11] = [
    Column::Balance,
    Column::Xp,
    Column::Level,
    Column::Health,
    Column::MaxHealth,
    Column::Attack,
    Column::Defense,
    Column::Speed,
    Column::StatPoints,
    Column::SkillPoints,
    Column::UpdatedAt,
];

fn under_way(dungeon_id: &str) -> Select<run::Entity> {
    run::Entity::find()
        .filter(run::Column::DungeonId.eq(dungeon_id))
        .filter(run::Column::Status.eq(ACTIVE))
}

/// Pays the games under way in the dungeon and counts them. One left idle for
/// too long is lost, as everywhere else. `db` is a transaction that then
/// deletes the dungeon: it stays locked until there.
pub(super) async fn pay_under_way(
    db: &impl ConnectionTrait,
    settings: &economy_config::Model,
    dungeon_id: &str,
) -> Result<usize, DbErr> {
    // The players before the dungeon, in the order the game locks them: a
    // fight in progress ends first.
    let known: Vec<String> = under_way(dungeon_id)
        .select_only()
        .column(run::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    let players = player::Entity::find()
        .filter(Column::GuildId.eq(settings.guild_id.as_str()))
        .filter(Column::UserId.is_in(known))
        .order_by_asc(Column::Id)
        .lock_exclusive()
        .all(db)
        .await?;
    // From here no game starts in it. One that just did has nothing to pay.
    dungeon::Entity::find_by_id(dungeon_id)
        .select_only()
        .column(dungeon::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(db)
        .await?;

    let patience = rules::in_place(settings, rules::DUNGEON_PATIENCE);
    let oldest = now() - TimeDelta::minutes(i64::from(patience));
    let runs = under_way(dungeon_id)
        .filter(run::Column::LastActionAt.gte(oldest))
        .all(db)
        .await?;
    let paid: Vec<(&player::Model, &run::Model)> = runs
        .iter()
        .filter_map(|run| {
            let who = players.iter().find(|player| player.user_id == run.user_id);
            who.map(|who| (who, run))
        })
        .collect();
    give_loot(db, &settings.guild_id, &paid).await?;
    pay(db, settings, &paid).await?;
    Ok(paid.len())
}

/// The names of the items a game holds, as the bot wrote them.
fn loot(run: &run::Model) -> impl Iterator<Item = &str> {
    let entries = run.loot.as_array().into_iter().flatten();
    let names = entries.filter_map(|entry| entry.get("itemName").and_then(Value::as_str));
    names.filter(|name| !name.is_empty())
}

/// Puts the loot in the bags. An item that no longer exists is lost.
async fn give_loot(
    db: &impl ConnectionTrait,
    data_id: &str,
    paid: &[(&player::Model, &run::Model)],
) -> Result<(), DbErr> {
    let names: HashSet<&str> = paid.iter().flat_map(|(_, run)| loot(run)).collect();
    if names.is_empty() {
        return Ok(());
    }
    let of_server = item::Column::GuildId.eq(data_id);
    let seen = Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(of_server.clone());
    // The item of the server comes last, and takes the place of the shipped one.
    let items: Vec<(String, String)> = item::Entity::find()
        .select_only()
        .columns([item::Column::Name, item::Column::Id])
        .filter(item::Column::Name.is_in(names))
        .filter(seen)
        .order_by_asc(item::Column::GuildId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let items: HashMap<String, String> = items.into_iter().collect();

    let mut given: HashMap<(&str, &str), i32> = HashMap::new();
    for (player, run) in paid {
        for item_id in loot(run).filter_map(|name| items.get(name)) {
            *given
                .entry((player.id.as_str(), item_id.as_str()))
                .or_default() += 1;
        }
    }
    if given.is_empty() {
        return Ok(());
    }
    // An old line below zero starts again from zero, as for a gift.
    let held = Expr::col((owned::Entity, owned::Column::Quantity));
    let held = Func::greatest([held, Expr::val(0)]);
    let more = Expr::col((Alias::new("excluded"), owned::Column::Quantity));
    let rows = given
        .into_iter()
        .map(|((profile_id, item_id), quantity)| owned::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            rpg_profile_id: Set(profile_id.to_string()),
            item_id: Set(item_id.to_string()),
            quantity: Set(quantity),
        });
    owned::Entity::insert_many(rows)
        .on_conflict(
            OnConflict::columns([owned::Column::RpgProfileId, owned::Column::ItemId])
                .value(owned::Column::Quantity, Expr::expr(held).add(more))
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Pays the coins and the experience, then the levels they bring: a character
/// that grows is healed. The rows are locked: they are written as computed.
async fn pay(
    db: &impl ConnectionTrait,
    settings: &economy_config::Model,
    paid: &[(&player::Model, &run::Model)],
) -> Result<(), DbErr> {
    let points = rules::in_place(settings, "statPointsPerLevel");
    let mut earned: HashMap<&str, (&player::Model, i32, i32)> = HashMap::new();
    for (player, run) in paid {
        let (_, coins, xp) = earned.entry(player.id.as_str()).or_insert((player, 0, 0));
        *coins = coins.saturating_add(run.coins_earned);
        *xp = xp.saturating_add(run.xp_earned);
    }
    let mut grown = Vec::new();
    let mut rows = Vec::new();
    for (player, coins, xp) in earned.into_values() {
        if coins <= 0 && xp <= 0 {
            continue;
        }
        let mut after = player.clone();
        after.balance = after.balance.saturating_add(coins);
        after.xp = after.xp.saturating_add(xp);
        let gained = growth(after.level, after.xp).filter(|_| xp > 0);
        if let Some(gained) = gained {
            grow(&mut after, gained, points);
            grown.push(after);
        } else {
            rows.push(player::ActiveModel {
                id: Unchanged(after.id),
                balance: Set(after.balance),
                xp: Set(after.xp),
                updated_at: Set(now()),
                ..<player::ActiveModel as Default>::default()
            });
        }
    }
    if !grown.is_empty() {
        let belongings = Belongings::of(db, settings, &grown).await?;
        for mut player in grown {
            // Whole and far below the limit of an i32.
            player.health = belongings.statistics_of(&player).max_health as i32;
            rows.push(grown_row(player));
        }
    }
    update_each(db, Column::Id, &PAID, &rows).await
}

fn grow(player: &mut player::Model, gained: Growth, points: i32) {
    let Growth { levels, xp } = gained;
    player.level += levels;
    player.xp -= xp;
    player.max_health += HEALTH_PER_LEVEL * levels;
    player.attack += STAT_PER_LEVEL * levels;
    player.defense += STAT_PER_LEVEL * levels;
    player.speed += STAT_PER_LEVEL * levels;
    player.stat_points += points * levels;
    player.skill_points += SKILL_POINTS_PER_LEVEL * levels;
}

fn grown_row(player: player::Model) -> player::ActiveModel {
    player::ActiveModel {
        id: Unchanged(player.id),
        balance: Set(player.balance),
        xp: Set(player.xp),
        level: Set(player.level),
        health: Set(player.health),
        max_health: Set(player.max_health),
        attack: Set(player.attack),
        defense: Set(player.defense),
        speed: Set(player.speed),
        stat_points: Set(player.stat_points),
        skill_points: Set(player.skill_points),
        updated_at: Set(now()),
        ..<player::ActiveModel as Default>::default()
    }
}
