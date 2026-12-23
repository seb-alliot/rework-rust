//! `POST /economy/reset`: `{ component }`, puts a part of the game of a server
//! back as it was the first day, or all of it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{ActiveValue::Unchanged, QueryTrait, TransactionTrait};

use super::{
    difficulty_scale::USUAL,
    enter,
    item_references::{Change, follow_in_recipes, follow_in_rewards},
    player_changes::SLOTS,
    refused, written,
};
use crate::{
    common::{db::now, request::JsonBody, response::Failure},
    entities::{
        economy_config as config, member_level, rpg_adventure_event as adventure, rpg_fish as fish,
        rpg_fish_book_reward as book, rpg_guild as team, rpg_inventory_item as owned,
        rpg_item as item, rpg_monster as monster, rpg_profile as player, rpg_quest as quest,
        rpg_raid as raid, rpg_raid_boss as raid_boss, rpg_title as title,
    },
    guild::{access::InGuild, network::data_server},
};

/// The parts that go back on their own, as the journal names them.
const PARTS: [(&str, &str); 7] = [
    ("all", "Global (tout réinitialiser)"),
    ("profiles", "Profils des joueurs"),
    ("items", "Objets de la boutique"),
    ("config", "Configuration"),
    ("guilds", "Guildes RPG"),
    ("titles", "Titres RPG"),
    ("bestiary", "Bestiaire du serveur"),
];
/// A database takes so many values in a statement and no more.
const ROWS_AT_ONCE: usize = 1_000;

/// Removes the rows of the server from a table naming it in `guild_id`.
async fn clear<E: EntityTrait>(
    db: &impl ConnectionTrait,
    guild_id: E::Column,
    data_id: &str,
) -> Result<(), DbErr> {
    E::delete_many()
        .filter(guild_id.eq(data_id))
        .exec(db)
        .await?;
    Ok(())
}

/// The settings, written again with their defaults. Alone, the difficulties
/// stay: they tell how the monsters and the prices were rewritten, and
/// choosing one again would multiply them twice.
async fn reset_settings(
    db: &impl ConnectionTrait,
    data_id: &str,
    is_whole: bool,
) -> Result<(), DbErr> {
    let before = config::Entity::find_by_id(data_id).one(db).await?;
    clear::<config::Entity>(db, config::Column::GuildId, data_id).await?;
    let mut row = config::ActiveModel {
        guild_id: Set(data_id.to_string()),
        ..Default::default()
    };
    if let Some(before) = before.filter(|_| !is_whole) {
        row.boss_difficulty = Set(before.boss_difficulty);
        row.monster_difficulty = Set(before.monster_difficulty);
        row.shop_difficulty = Set(before.shop_difficulty);
    }
    row.insert(db).await?;
    Ok(())
}

/// The items of the server. What names them forgets them, unless it goes too.
async fn reset_items(
    db: &impl ConnectionTrait,
    data_id: &str,
    is_whole: bool,
) -> Result<(), DbErr> {
    let items: Vec<(String, String)> = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Name])
        .filter(item::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(db)
        .await?;
    for slot in SLOTS {
        let of_server = item::Entity::find()
            .select_only()
            .column(item::Column::Id)
            .filter(item::Column::GuildId.eq(data_id))
            .into_query();
        player::Entity::update_many()
            .col_expr(slot, Expr::value(None::<String>))
            .col_expr(player::Column::UpdatedAt, Expr::value(now()))
            .filter(player::Column::GuildId.eq(data_id))
            .filter(slot.in_subquery(of_server))
            .exec(db)
            .await?;
    }
    clear::<item::Entity>(db, item::Column::GuildId, data_id).await?;
    if is_whole {
        return Ok(());
    }
    if !items.is_empty() {
        let change = Change {
            from: items.iter().map(|(_, name)| name.as_str()).collect(),
            to: None,
        };
        follow_in_rewards(db, data_id, &change).await?;
        follow_in_recipes(db, data_id, &change).await?;
    }
    config::Entity::update_many()
        .col_expr(config::Column::ShopDifficulty, Expr::value(USUAL))
        .filter(config::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(())
}

/// The monsters of the server: the shipped ones come back by themselves.
async fn reset_bestiary(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    clear::<monster::Entity>(db, monster::Column::GuildId, data_id).await?;
    config::Entity::update_many()
        .col_expr(config::Column::BossDifficulty, Expr::value(USUAL))
        .col_expr(config::Column::MonsterDifficulty, Expr::value(USUAL))
        .filter(config::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(())
}

/// The titles of the server. The database takes them back everywhere but from
/// the journeys, which keep them in JSON.
async fn reset_titles(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    let titles: Vec<String> = title::Entity::find()
        .select_only()
        .column(title::Column::Id)
        .filter(title::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(db)
        .await?;
    if titles.is_empty() {
        return Ok(());
    }
    let adventures: Vec<(String, Value)> = adventure::Entity::find()
        .select_only()
        .columns([adventure::Column::Id, adventure::Column::Choices])
        .filter(adventure::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(db)
        .await?;
    for (id, mut choices) in adventures {
        let mut is_changed = false;
        for choice in choices.as_array_mut().into_iter().flatten() {
            let given = choice.get("titleId").and_then(Value::as_str);
            if given.is_some_and(|given| titles.iter().any(|title| title == given)) {
                choice["titleId"] = Value::Null;
                is_changed = true;
            }
        }
        if is_changed {
            let row = adventure::ActiveModel {
                id: Unchanged(id),
                choices: Set(choices),
                ..Default::default()
            };
            row.update(db).await?;
        }
    }
    clear::<title::Entity>(db, title::Column::GuildId, data_id).await
}

/// The coins every level up to `level` gave: twenty times its number each.
// Bot: levelingService.ts, `totalLevelUpCoins`.
fn coins_of_levels(level: i32) -> i64 {
    let level = i64::from(level);
    10 * level * (level + 1)
}

/// The players. The coins earned by climbing the levels of the server come
/// from its activity, not from the game: they are given back. How many
/// players get some, and the coins.
async fn reset_players(db: &impl ConnectionTrait, data_id: &str) -> Result<(u64, i64), DbErr> {
    let of_server = player::Entity::find()
        .select_only()
        .column(player::Column::Id)
        .filter(player::Column::GuildId.eq(data_id))
        .into_query();
    owned::Entity::delete_many()
        .filter(owned::Column::RpgProfileId.in_subquery(of_server))
        .exec(db)
        .await?;
    clear::<player::Entity>(db, player::Column::GuildId, data_id).await?;

    let climbed: Vec<(String, i32)> = member_level::Entity::find()
        .select_only()
        .columns([member_level::Column::UserId, member_level::Column::Level])
        .filter(member_level::Column::GuildId.eq(data_id))
        .filter(member_level::Column::Level.gt(0))
        .into_tuple()
        .all(db)
        .await?;
    let (mut players, mut coins) = (0, 0);
    for some in climbed.chunks(ROWS_AT_ONCE) {
        let rows = some.iter().map(|(user_id, level)| {
            let earned = coins_of_levels(*level);
            coins += earned;
            player::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.to_string()),
                user_id: Set(user_id.clone()),
                balance: Set(i32::try_from(earned).unwrap_or(i32::MAX)),
                last_energy_tick: Set(Some(now())),
                created_at: Set(now()),
                updated_at: Set(now()),
                ..Default::default()
            }
        });
        let rows: Vec<player::ActiveModel> = rows.collect();
        let added = player::Entity::insert_many(rows)
            .on_conflict_do_nothing_on([player::Column::GuildId, player::Column::UserId])
            .exec_without_returning(db)
            .await?;
        if let sea_orm::TryInsertResult::Inserted(added) = added {
            players += added;
        }
    }
    Ok((players, coins))
}

/// `POST /economy/reset`. All of it or nothing: what fails leaves the game as
/// it was.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    const WRONG: StatusCode = StatusCode::BAD_REQUEST;

    let db = &engine.db;
    enter(db, &member).await?;
    let part = body.get("component").and_then(Value::as_str);
    let Some(part) = part.filter(|part| !part.is_empty()) else {
        return Err(refused(WRONG, "api.game_reset_missing"));
    };
    let known = PARTS.iter().find(|(known, _)| *known == part);
    let Some((_, label)) = known else {
        return Err(refused(WRONG, "api.game_reset_unknown"));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let is_whole = part == "all";
    let includes = |other: &str| is_whole || part == other;

    let transaction = db.begin().await?;
    if includes("items") {
        reset_items(&transaction, data_id, is_whole).await?;
    }
    if includes("guilds") {
        clear::<team::Entity>(&transaction, team::Column::GuildId, data_id).await?;
    }
    if is_whole {
        clear::<raid::Entity>(&transaction, raid::Column::GuildId, data_id).await?;
        clear::<raid_boss::Entity>(&transaction, raid_boss::Column::GuildId, data_id).await?;
        clear::<quest::Entity>(&transaction, quest::Column::GuildId, data_id).await?;
        clear::<fish::Entity>(&transaction, fish::Column::GuildId, data_id).await?;
        clear::<book::Entity>(&transaction, book::Column::GuildId, data_id).await?;
    }
    if includes("bestiary") {
        reset_bestiary(&transaction, data_id).await?;
    }
    if includes("titles") {
        reset_titles(&transaction, data_id).await?;
    }
    let (players, coins) = if includes("profiles") {
        reset_players(&transaction, data_id).await?
    } else {
        (0, 0)
    };
    if includes("config") {
        reset_settings(&transaction, data_id, is_whole).await?;
    }
    transaction.commit().await?;

    let mut details = format!("Composant réinitialisé : {label}");
    if players > 0 {
        details += &format!(" - {coins} pièces de niveau restituées à {players} membre(s)");
    }
    let action = "Réinitialisation Économie/RPG";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}
