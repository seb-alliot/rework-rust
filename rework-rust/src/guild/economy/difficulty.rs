//! `POST /economy/monsters/difficulty` and `/economy/items/difficulty`:
//! `{ difficulty, preview }`, rewrites the monsters or the prices of a server
//! for another difficulty.
//!
//! No fight reads the difficulty: it is kept to know from where to start the
//! next time. What feeds another module is never touched, the clan points and
//! the items giving levels: the ranking of the server is balanced on them.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition, IntoActiveModel, TransactionTrait};

use super::{
    bestiary::Bestiary,
    bestiary_export::drops,
    difficulty_scale::{
        COINS, DIFFICULTIES, DROP_CHANCE, Move, PRICE, RESPAWN, STATISTICS, USUAL, known, rounded,
    },
    enter, refused,
    reward_checks::items_of,
    settings, written,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    entities::{
        economy_config as config, rpg_item as item,
        rpg_monster::{ActiveModel, Entity, Model},
    },
    guild::{access::InGuild, network::data_server},
};

/// A drop never disappears, and never hides those after it: a victory draws a
/// single one, in their order.
const LEAST_CHANCE: f64 = 0.01;
const BEST_CHANCE: f64 = 0.95;
const RESPAWN_HOURS: (f64, f64) = (1.0, 720.0);
const PRICES: (f64, f64) = (0.0, 1_000_000.0);

/// The difficulty asked, and whether it is only to see what it would change.
fn asked(body: &Value) -> Result<(&'static str, bool), Failure> {
    let sent = body.get("difficulty").and_then(Value::as_str);
    let chosen = DIFFICULTIES.into_iter().find(|known| Some(*known) == sent);
    let chosen =
        chosen.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.game_difficulty_unknown"))?;
    Ok((chosen, body.get("preview") == Some(&Value::Bool(true))))
}

/// The names of the items giving something in another module: a drop only
/// names its item.
async fn names_giving_elsewhere(db: &ADb, data_id: &str) -> Result<HashSet<String>, DbErr> {
    let names: Vec<String> = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(items_of(data_id))
        .filter(
            Condition::any()
                .add(item::Column::LevelXpReward.gt(0))
                .add(item::Column::ClanPointsReward.gt(0)),
        )
        .into_tuple()
        .all(db)
        .await?;
    Ok(names.into_iter().collect())
}

/// The drops of a monster at the new difficulty.
struct Rescaled {
    drops: Vec<Value>,
    is_changed: bool,
    /// Those left as they were for what they give in another module.
    kept: usize,
}

fn rescaled_drops(
    monster: &Model,
    giving_elsewhere: &HashSet<String>,
    difficulty: Move<'_>,
) -> Rescaled {
    let mut rescaled = Rescaled {
        drops: drops(&monster.drops),
        is_changed: false,
        kept: 0,
    };
    let chance_ratio = difficulty.ratio(DROP_CHANCE, monster.level);
    let coin_ratio = difficulty.ratio(COINS, monster.level);
    for drop in &mut rescaled.drops {
        let name = drop["itemName"].as_str().unwrap_or_default();
        if giving_elsewhere.contains(name) {
            rescaled.kept += 1;
            continue;
        }
        let (chance, coins) = (
            drop["chance"].as_f64().unwrap_or(0.0),
            drop["coinBonus"].as_i64().unwrap_or(0),
        );
        // A certain drop was written by hand: it may stay certain.
        let best = if chance >= 1.0 { 1.0 } else { BEST_CHANCE };
        let new_chance = rounded(chance * chance_ratio * 1000.0) / 1000.0;
        let new_chance = new_chance.max(LEAST_CHANCE).min(best);
        let new_coins = rounded(coins as f64 * coin_ratio).max(0.0) as i64;
        if new_chance != chance || new_coins != coins {
            rescaled.is_changed = true;
            drop["chance"] = json!(new_chance);
            drop["coinBonus"] = json!(new_coins);
        }
    }
    rescaled
}

/// `POST /economy/monsters/difficulty`: `{ scope }` is `boss` or `monster`.
/// A shipped monster gets a copy of the server's own, whose starting point is
/// always the usual difficulty.
pub async fn of_monsters(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let of_bosses = match body.get("scope").and_then(Value::as_str) {
        Some("boss") => true,
        Some("monster") => false,
        _ => {
            let why = "api.game_difficulty_scope_missing";
            return Err(refused(StatusCode::BAD_REQUEST, why));
        }
    };
    let (to, is_preview) = asked(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let (settings, bestiary, giving_elsewhere) = tokio::try_join!(
        settings::of_server(db, &data_id),
        Bestiary::of_server(db, &data_id),
        names_giving_elsewhere(db, &data_id),
    )?;
    let from = known(if of_bosses {
        &settings.boss_difficulty
    } else {
        &settings.monster_difficulty
    });

    let mut preview = Vec::new();
    let mut kept_drops = 0;
    let (mut changed, mut copied) = (Vec::new(), Vec::new());
    for monster in bestiary.shown().filter(|one| one.is_boss == of_bosses) {
        let is_shipped = monster.guild_id.is_none();
        let difficulty = Move {
            from: if is_shipped { USUAL } else { from },
            to,
        };
        let drops = rescaled_drops(monster, &giving_elsewhere, difficulty);
        kept_drops += drops.kept;
        let respawn = monster.boss_respawn_hours.map(|hours| {
            if monster.is_boss {
                difficulty.whole(hours, RESPAWN, monster.level, RESPAWN_HOURS)
            } else {
                hours
            }
        });

        let mut row = <ActiveModel as Default>::default();
        let (mut before, mut after) = (Map::new(), Map::new());
        let mut is_changed = drops.is_changed || respawn != monster.boss_respawn_hours;
        for statistic in &STATISTICS {
            let of = statistic.of;
            let old = of(monster);
            let factors = statistic.factors;
            let new = difficulty.whole(old, factors, monster.level, statistic.limits);
            is_changed |= new != old;
            before.insert(statistic.name.to_string(), json!(old));
            after.insert(statistic.name.to_string(), json!(new));
            row.set(statistic.column, new.into());
        }
        if !is_changed {
            continue;
        }
        preview.push(json!({
            "name": monster.name,
            "level": monster.level,
            "before": before,
            "after": after,
        }));
        row.drops = Set(Value::Array(drops.drops));
        row.boss_respawn_hours = Set(respawn);
        if is_shipped {
            let copy = monster.clone().into_active_model();
            copied.push(ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(Some(data_id.clone())),
                health: row.health,
                attack: row.attack,
                defense: row.defense,
                speed: row.speed,
                xp_reward: row.xp_reward,
                coin_reward: row.coin_reward,
                drops: row.drops,
                boss_respawn_hours: row.boss_respawn_hours,
                ..copy
            });
        } else {
            row.id = Unchanged(monster.id.clone());
            changed.push(row);
        }
    }

    let updated = preview.len();
    if !is_preview {
        let transaction = db.begin().await?;
        for row in changed {
            row.update(&transaction).await?;
        }
        if !copied.is_empty() {
            Entity::insert_many(copied)
                .exec_without_returning(&transaction)
                .await?;
        }
        let mut row = config::ActiveModel {
            guild_id: Unchanged(data_id),
            ..Default::default()
        };
        if of_bosses {
            row.boss_difficulty = Set(to.to_string());
        } else {
            row.monster_difficulty = Set(to.to_string());
        }
        row.update(&transaction).await?;
        transaction.commit().await?;

        let scope = if of_bosses { "Boss" } else { "Monstres" };
        let details = format!("{scope} : {from} vers {to} - {updated} fiche(s) réécrite(s)");
        let action = "Difficulté du bestiaire RPG";
        written(&engine, &member, "Manuel", action, &details).await;
    }
    Ok(Json(json!({
        "success": true,
        "difficulty": to,
        "updated": updated,
        "preview": preview,
        "protectedDrops": kept_drops,
        "dryRun": is_preview,
    }))
    .into_response())
}

/// `POST /economy/items/difficulty`: the prices of the items of the server.
/// The shipped ones are counted only: bags and recipes hold them by their
/// identifier, which a copy wouldn't have.
pub async fn of_prices(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let (to, is_preview) = asked(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let items = item::Entity::find()
        .filter(item::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(item::Column::Price)
        .order_by_asc(item::Column::Name)
        .all(db);
    let shipped = item::Entity::find()
        .filter(item::Column::GuildId.is_null())
        .count(db);
    let (settings, items, shipped) =
        tokio::try_join!(settings::of_server(db, &data_id), items, shipped)?;
    let from = known(&settings.shop_difficulty);
    let difficulty = Move { from, to };

    let mut preview = Vec::new();
    let mut kept = 0;
    let mut changed = Vec::new();
    for item in items {
        if item.level_xp_reward > 0 || item.clan_points_reward > 0 || item.raid_assault_bonus > 0 {
            kept += 1;
            continue;
        }
        let price = difficulty.whole(item.price, PRICE, item.level_required, PRICES);
        if price == item.price {
            continue;
        }
        preview.push(json!({
            "name": item.name,
            "emoji": item.emoji,
            "before": item.price,
            "after": price,
        }));
        changed.push(item::ActiveModel {
            id: Unchanged(item.id),
            price: Set(price),
            ..Default::default()
        });
    }

    let updated = preview.len();
    if !is_preview {
        let transaction = db.begin().await?;
        for row in changed {
            row.update(&transaction).await?;
        }
        let row = config::ActiveModel {
            guild_id: Unchanged(data_id),
            shop_difficulty: Set(to.to_string()),
            ..Default::default()
        };
        row.update(&transaction).await?;
        transaction.commit().await?;

        let details = format!("Boutique : {from} vers {to} - {updated} prix modifié(s)");
        let action = "Difficulté des prix RPG";
        written(&engine, &member, "Manuel", action, &details).await;
    }
    Ok(Json(json!({
        "success": true,
        "difficulty": to,
        "updated": updated,
        "preview": preview,
        "protectedItems": kept,
        "catalogItems": shipped,
        "dryRun": is_preview,
    }))
    .into_response())
}
