//! `POST /economy/raid/bosses`, `DELETE /economy/raid/bosses/{boss_id}` and
//! `POST /economy/raid/seed`: the bosses a server fights as a whole.
//! Starting a raid announces it on Discord: the bot keeps it.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;
use sea_query::{Func, Order};

use super::{enter, raid_spells, refused, settings, written};
use crate::{
    common::{
        db::now,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, cut, length, text},
        whole_row::whole_row,
    },
    entities::{
        economy_config as config, rpg_raid as raid,
        rpg_raid_boss::{ActiveModel, Column, Entity, Model},
    },
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
const MOST_SPELLS: usize = 6;
const USUAL_EMOJI: &str = "🐲";
/// As far as the players climb: nothing stops them.
const LEVEL: RangeInclusive<i32> = 1..=1_000_000;
const STATISTIC: RangeInclusive<i32> = 1..=1_000_000;
const SCHEDULED: &str = "SCHEDULED";

/// A boss the game ships with.
pub(super) struct Shipped {
    pub name: &'static str,
    description: &'static str,
    emoji: &'static str,
    level: i32,
    attack: i32,
    defense: i32,
    speed: i32,
    spells: &'static [&'static str],
}

pub(super) const SHIPPED: [Shipped; 4] = [
    Shipped {
        name: "Colosse de Rouille",
        description: "Une carcasse de siège que personne n'a fini de démonter. Elle encaisse plus qu'elle ne frappe.",
        emoji: "🗿",
        level: 15,
        attack: 52,
        defense: 48,
        speed: 8,
        spells: &["stone_carapace", "crushing_blow"],
    },
    Shipped {
        name: "Hydre Ancestrale",
        description: "Chaque tête recousue rend la suivante plus affamée. La laisser respirer, c'est tout recommencer.",
        emoji: "🐍",
        level: 20,
        attack: 68,
        defense: 30,
        speed: 18,
        spells: &["devouring_maw", "armor_breaker", "frenzy"],
    },
    Shipped {
        name: "Seigneur des Cendres",
        description: "Il ne défend rien. Il attend simplement que vous frappiez assez longtemps pour brûler.",
        emoji: "🔥",
        level: 25,
        attack: 84,
        defense: 38,
        speed: 22,
        spells: &["burning_scales", "terrifying_roar", "last_breath"],
    },
    Shipped {
        name: "Dévoreur d'Étoiles",
        description: "Ce qui reste quand une constellation a fini d'être digérée. Le raid des serveurs qui ont tout vu.",
        emoji: "🌌",
        level: 30,
        attack: 104,
        defense: 56,
        speed: 26,
        spells: &[
            "armor_breaker",
            "stone_carapace",
            "devouring_maw",
            "last_breath",
        ],
    },
];

#[derive(Deserialize)]
pub struct BossInPath {
    boss_id: String,
}

fn invalid(why: &str) -> Failure {
    Failure::refused(WRONG, why)
}

/// The spells `ids` names, whole.
fn spells(ids: &[&str]) -> Vec<Value> {
    let offered = raid_spells::offered();
    let offered = offered.as_array().map(Vec::as_slice).unwrap_or_default();
    ids.iter()
        .filter_map(|id| offered.iter().find(|spell| spell["id"] == **id))
        .cloned()
        .collect()
}

/// The spells sent for a boss, each once. They are chosen among those of the
/// game: one written by hand could strike as hard as it likes.
fn sent_spells(sent: Option<&Value>) -> Result<Vec<Value>, Failure> {
    let Some(sent) = sent else {
        return Ok(Vec::new());
    };
    let sent = sent
        .as_array()
        .ok_or_else(|| refused(WRONG, "api.raid_spells_invalid"))?;
    if sent.len() > MOST_SPELLS {
        return Err(invalid(&tf("api.raid_too_many_spells", &[MOST_SPELLS])));
    }
    let ids: Vec<&str> = sent.iter().map(|id| text(Some(id))).collect();
    for (place, id) in ids.iter().enumerate() {
        let known = spells(&[*id]);
        let Some(spell) = known.first() else {
            let id = if id.is_empty() { "?" } else { *id };
            return Err(invalid(&tf("api.raid_spell_unknown", &[id])));
        };
        if ids[..place].contains(id) {
            let name = text(spell.get("name"));
            return Err(invalid(&tf("api.raid_spell_twice", &[name])));
        }
    }
    Ok(spells(&ids))
}

fn read(body: &Value) -> Result<ActiveModel, Failure> {
    let field = |name: &str| body.get(name);
    let name = text(field("name"));
    if name.is_empty() {
        return Err(invalid(&t("api.raid_boss_name_missing")));
    }
    if length(name) > LONGEST_NAME {
        return Err(invalid(&tf("api.raid_boss_name_too_long", &[LONGEST_NAME])));
    }
    let description = cut(text(field("description")), LONGEST_DESCRIPTION);
    if description.is_empty() {
        return Err(invalid(&t("api.raid_boss_description_missing")));
    }
    let emoji = Some(text(field("emoji"))).filter(|emoji| !emoji.is_empty());
    let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
    Ok(ActiveModel {
        name: Set(name.to_string()),
        description: Set(description.to_string()),
        emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
        level: number("level", LEVEL, 20),
        attack: number("attack", STATISTIC, 60),
        defense: number("defense", STATISTIC, 35),
        speed: number("speed", STATISTIC, 20),
        spells: Set(Value::Array(sent_spells(field("spellIds"))?)),
        enabled: Set(field("enabled") != Some(&Value::Bool(false))),
        ..Default::default()
    })
}

/// The boss the raid to come should have: the one the server chose, else the
/// one already drawn, else another one drawn.
async fn boss_to_come(
    db: &ADb,
    chosen: &config::Model,
    drawn: Option<&str>,
) -> Result<Option<Model>, DbErr> {
    let playable = || {
        Entity::find()
            .filter(Column::GuildId.eq(chosen.guild_id.as_str()))
            .filter(Column::Enabled.eq(true))
    };
    let name = chosen.raid_boss_name.as_deref();
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        let fixed = playable().filter(Column::Name.eq(name)).one(db).await?;
        if fixed.is_some() {
            return Ok(fixed);
        }
    }
    if let Some(drawn) = drawn {
        let drawn = playable().filter(Column::Id.eq(drawn)).one(db).await?;
        if drawn.is_some() {
            return Ok(drawn);
        }
    }
    playable()
        .order_by(Expr::expr(Func::random()), Order::Asc)
        .one(db)
        .await
}

/// Writes the boss again on the raid to come: it keeps a copy of it, drawn up
/// to a week ahead. What fails is told, nothing more: the change that calls
/// this is already written.
pub(super) async fn follow_in_next_raid(db: &ADb, chosen: &config::Model) {
    if let Err(error) = try_follow(db, chosen).await {
        tracing::error!(%error, "boss du raid à venir non repris");
    }
}

async fn try_follow(db: &ADb, chosen: &config::Model) -> Result<(), DbErr> {
    let next = raid::Entity::find()
        .filter(raid::Column::GuildId.eq(chosen.guild_id.as_str()))
        .filter(raid::Column::Status.eq(SCHEDULED))
        .order_by_asc(raid::Column::OpensAt)
        .one(db)
        .await?;
    let Some(next) = next else {
        return Ok(());
    };
    let Some(boss) = boss_to_come(db, chosen, next.boss_id.as_deref()).await? else {
        return Ok(());
    };
    // Unless it opened in the meantime.
    raid::Entity::update_many()
        .set(raid::ActiveModel {
            boss_id: Set(Some(boss.id)),
            boss_name: Set(boss.name),
            boss_emoji: Set(boss.emoji),
            boss_level: Set(boss.level),
            boss_attack: Set(boss.attack),
            boss_defense: Set(boss.defense),
            boss_speed: Set(boss.speed),
            boss_spells: Set(Value::Array(raid_spells::of_boss(&boss.spells))),
            ..Default::default()
        })
        .filter(raid::Column::Id.eq(next.id))
        .filter(raid::Column::Status.eq(SCHEDULED))
        .exec(db)
        .await?;
    Ok(())
}

/// The server's choice of a boss goes by its name: it follows a new one, and
/// is forgotten with the boss.
async fn follow_in_settings(
    db: &ADb,
    data_id: &str,
    name: &str,
    new_name: Option<&str>,
) -> Result<(), DbErr> {
    let new_name = new_name.map(str::to_string);
    config::Entity::update_many()
        .col_expr(config::Column::RaidBossName, Expr::value(new_name))
        .filter(config::Column::GuildId.eq(data_id))
        .filter(config::Column::RaidBossName.eq(name))
        .exec(db)
        .await?;
    Ok(())
}

async fn find(db: &ADb, data_id: &str, boss_id: &str) -> Result<Model, Failure> {
    let boss = Entity::find_by_id(boss_id)
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.raid_boss_not_found"))?;
    if boss.guild_id != data_id {
        return Err(refused(StatusCode::FORBIDDEN, "api.raid_boss_elsewhere"));
    }
    Ok(boss)
}

/// `POST /economy/raid/bosses`: adds a boss, or writes the one whose `id` is
/// sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = read(&body)?;
    let name = text(body.get("name"));
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let data_id = data_server(db, &member.guild_id).await;
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.count(db).await? > 0 {
        let why = tf("api.raid_boss_name_taken", &[name]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (boss, action) = if let Some(id) = id {
        let before = find(db, &data_id, id).await?;
        let row = ActiveModel {
            id: Unchanged(before.id),
            ..columns
        };
        let boss = row.update(db).await?;
        if boss.name != before.name {
            follow_in_settings(db, &data_id, &before.name, Some(&boss.name)).await?;
        }
        (boss, "Modification boss de raid")
    } else {
        let row = ActiveModel {
            guild_id: Set(data_id.clone()),
            ..columns
        };
        (row.insert(db).await?, "Création boss de raid")
    };
    follow_in_next_raid(db, &settings::of_server(db, &data_id).await?).await;

    let details = format!("{} (niv. {})", boss.name, boss.level);
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "boss": whole_row(&boss) })).into_response())
}

/// `DELETE /economy/raid/bosses/{boss_id}`. The past raids keep what they
/// copied of it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BossInPath { boss_id }): Path<BossInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let boss = find(db, &data_id, &boss_id).await?;
    Entity::delete_by_id(boss_id).exec(db).await?;
    follow_in_settings(db, &data_id, &boss.name, None).await?;
    follow_in_next_raid(db, &settings::of_server(db, &data_id).await?).await;

    let action = "Suppression boss de raid";
    written(&engine, &member, "Manuel", action, &boss.name).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `POST /economy/raid/seed`: brings back the shipped bosses the server no
/// longer has.
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let known: Vec<String> = Entity::find()
        .select_only()
        .column(Column::Name)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple()
        .all(db)
        .await?;
    let missing: Vec<ActiveModel> = SHIPPED
        .iter()
        .filter(|shipped| !known.iter().any(|name| name == shipped.name))
        .map(|shipped| ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.clone()),
            name: Set(shipped.name.to_string()),
            description: Set(shipped.description.to_string()),
            emoji: Set(shipped.emoji.to_string()),
            level: Set(shipped.level),
            attack: Set(shipped.attack),
            defense: Set(shipped.defense),
            speed: Set(shipped.speed),
            spells: Set(Value::Array(spells(shipped.spells))),
            artwork: Set(None),
            enabled: Set(true),
            created_at: Set(now()),
            updated_at: Set(now()),
        })
        .collect();
    let restored = missing.len();
    if restored > 0 {
        Entity::insert_many(missing)
            .on_conflict_do_nothing_on([Column::GuildId, Column::Name])
            .exec_without_returning(db)
            .await?;
    }

    let details = format!("{restored} boss livré(s) de base rétabli(s)");
    let action = "Restauration des boss de raid";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "restored": restored })).into_response())
}
