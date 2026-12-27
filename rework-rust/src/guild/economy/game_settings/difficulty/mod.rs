//! `POST /economy/monsters/difficulty` and `/economy/items/difficulty`:
//! `{ difficulty, preview }`, rewrites the monsters or the prices of a server
//! for another difficulty.
//!
//! No fight reads the difficulty: it is kept to know from where to start the
//! next time. What feeds another module is never touched, the clan points and
//! the items giving levels: the ranking of the server is balanced on them.
mod answers;
mod drop_chances;

pub use answers::{DifficultyAnswer, MonsterCounts, PriceCounts, RewrittenMonster, RewrittenPrice};

use std::collections::BTreeMap;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::{ActiveValue::Unchanged, IntoActiveModel, TransactionTrait};

use super::{
    difficulty_scale::{DIFFICULTIES, Move, PRICE, RESPAWN, STATISTICS, USUAL, known},
    settings,
};
use crate::{
    creatures::known_monsters::Bestiary, enter, many_rows::update_each, record_write, refused,
};
use base_web::{request::JsonBody, response::Failure};
use drop_chances::{names_giving_elsewhere, rescaled_drops};
use entities_games::{
    economy_config as config, rpg_item as item,
    rpg_monster::{ActiveModel, Column, Entity, Model},
};
use guild_core::{access::InGuild, network::data_server};

const RESPAWN_HOURS: (f64, f64) = (1.0, 720.0);

const PRICES: (f64, f64) = (0.0, 1_000_000.0);

/// The difficulty asked, and whether it is only to see what it would change.
fn asked_difficulty(body: &Value) -> Result<(&'static str, bool), Failure> {
    let sent = body.get("difficulty").and_then(Value::as_str);
    let chosen = DIFFICULTIES.into_iter().find(|known| Some(*known) == sent);
    let chosen =
        chosen.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.game_difficulty_unknown"))?;
    Ok((chosen, body.get("preview") == Some(&Value::Bool(true))))
}

/// The monsters rewritten, those of the server and the shipped ones copied.
#[derive(Default)]
struct Rewriting<'a> {
    preview: Vec<RewrittenMonster<'a>>,
    kept_drops: usize,
    changed: Vec<ActiveModel>,
    copied: Vec<ActiveModel>,
}

impl<'a> Rewriting<'a> {
    /// Rewrites `monster`, a shipped one from the usual difficulty.
    fn add(
        &mut self,
        monster: &'a Model,
        difficulty: Move<'_>,
        giving_elsewhere: &HashSet<String>,
        data_id: &str,
    ) {
        let is_shipped = monster.guild_id.is_none();
        let difficulty = Move {
            from: if is_shipped { USUAL } else { difficulty.from },
            to: difficulty.to,
        };
        let drops = rescaled_drops(monster, giving_elsewhere, difficulty);
        self.kept_drops += drops.kept;
        let respawn = monster.boss_respawn_hours.map(|hours| {
            if monster.is_boss {
                difficulty.whole(hours, RESPAWN, monster.level, RESPAWN_HOURS)
            } else {
                hours
            }
        });

        let mut row = <ActiveModel as Default>::default();
        let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
        let mut is_changed = drops.is_changed || respawn != monster.boss_respawn_hours;
        for statistic in &STATISTICS {
            let of = statistic.of;
            let old = of(monster);
            let factors = statistic.factors;
            let new = difficulty.whole(old, factors, monster.level, statistic.limits);
            is_changed |= new != old;
            before.insert(statistic.name, old);
            after.insert(statistic.name, new);
            row.set(statistic.column, new.into());
        }
        if !is_changed {
            return;
        }
        self.preview.push(RewrittenMonster {
            name: &monster.name,
            level: monster.level,
            before,
            after,
        });
        row.drops = Set(json!(drops.drops));
        row.boss_respawn_hours = Set(respawn);
        if is_shipped {
            let copy = monster.clone().into_active_model();
            self.copied.push(ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(Some(data_id.to_string())),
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
            self.changed.push(row);
        }
    }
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
    let (to, is_preview) = asked_difficulty(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let (settings, bestiary, giving_elsewhere) = tokio::try_join!(
        settings::of_server(db, &data_id),
        Bestiary::<Model>::of_server(db, &data_id),
        names_giving_elsewhere(db, &data_id),
    )?;
    let from = known(if of_bosses {
        &settings.boss_difficulty
    } else {
        &settings.monster_difficulty
    });

    let mut rewriting = Rewriting::default();
    for monster in bestiary.shown().filter(|one| one.is_boss == of_bosses) {
        rewriting.add(monster, Move { from, to }, &giving_elsewhere, &data_id);
    }
    let Rewriting {
        preview,
        kept_drops,
        changed,
        copied,
    } = rewriting;

    let updated = preview.len();
    if !is_preview {
        let transaction = db.begin().await?;
        let mut columns = STATISTICS.map(|statistic| statistic.column).to_vec();
        columns.extend([Column::Drops, Column::BossRespawnHours]);
        update_each(&transaction, Column::Id, &columns, &changed).await?;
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
        record_write(&engine, &member, "Manuel", action, &details).await;
    }
    Ok(Json(DifficultyAnswer {
        success: true,
        difficulty: to,
        updated,
        preview,
        counts: MonsterCounts {
            protected_drops: kept_drops,
        },
        dry_run: is_preview,
    })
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
    let (to, is_preview) = asked_difficulty(&body)?;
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
        preview.push(RewrittenPrice {
            name: item.name,
            emoji: item.emoji,
            before: item.price,
            after: price,
        });
        changed.push(item::ActiveModel {
            id: Unchanged(item.id),
            price: Set(price),
            ..Default::default()
        });
    }

    let updated = preview.len();
    if !is_preview {
        let transaction = db.begin().await?;
        update_each(
            &transaction,
            item::Column::Id,
            &[item::Column::Price],
            &changed,
        )
        .await?;
        let row = config::ActiveModel {
            guild_id: Unchanged(data_id),
            shop_difficulty: Set(to.to_string()),
            ..Default::default()
        };
        row.update(&transaction).await?;
        transaction.commit().await?;

        let details = format!("Boutique : {from} vers {to} - {updated} prix modifié(s)");
        let action = "Difficulté des prix RPG";
        record_write(&engine, &member, "Manuel", action, &details).await;
    }
    Ok(Json(DifficultyAnswer {
        success: true,
        difficulty: to,
        updated,
        preview,
        counts: PriceCounts {
            protected_items: kept,
            catalog_items: shipped,
        },
        dry_run: is_preview,
    })
    .into_response())
}
