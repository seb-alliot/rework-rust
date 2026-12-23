//! `GET /economy/dungeons`: the dungeons of the server, floor by floor, and
//! the bosses they may be made of.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{bestiary::Bestiary, enter};
use crate::{
    bot::relay::forward_to_bot,
    common::{format::iso_date, response::Failure, whole_row::whole_row},
    discord::present_members::{Known, known_members},
    entities::{
        rpg_dungeon::{Column, Entity},
        rpg_dungeon_run as run,
        rpg_monster::Model as Monster,
        rpg_title as title,
    },
    guild::{access::InGuild, network::data_server},
};

pub(super) const MOST_FLOORS: u8 = 10;
pub(super) const MOST_DUNGEONS: u8 = 20;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// How often a dungeon was entered, and how it ended.
#[derive(Clone, Copy, Default)]
struct Runs {
    all: i64,
    completed: i64,
    defeated: i64,
}

/// A boss as the form of a dungeon offers it. One the server switched off
/// stays playable in a dungeon.
fn offered(boss: &Monster) -> Value {
    json!({
        "name": boss.name,
        "emoji": boss.emoji,
        "level": boss.level,
        "health": boss.health,
        "attack": boss.attack,
        "defense": boss.defense,
        "speed": boss.speed,
        "xpReward": boss.xp_reward,
        "coinReward": boss.coin_reward,
        "enabled": boss.enabled,
    })
}

/// A floor, whose boss may have left the bestiary since.
fn floor(name: &str, boss: Option<&Monster>) -> Value {
    json!({
        "bossName": name,
        "found": boss.is_some(),
        "emoji": boss.map(|boss| &boss.emoji),
        "level": boss.map(|boss| boss.level),
        "bossEnabled": boss.map(|boss| boss.enabled),
    })
}

/// `GET /economy/dungeons`, by the level they ask for, then by name.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let bestiary = Bestiary::of_server(db, &data_id).await?;
    if bestiary.shipped().next().is_none() {
        // The bot writes the monsters of its game the first time.
        return Ok(forward_to_bot(request).await);
    }
    let dungeons = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(Column::LevelRequired)
        .order_by_asc(Column::Name)
        .all(db);
    let runs = run::Entity::find()
        .select_only()
        .column(run::Column::DungeonId)
        .column(run::Column::Status)
        .column_as(run::Column::Id.count(), "runs")
        .filter(run::Column::GuildId.eq(data_id.as_str()))
        .group_by(run::Column::DungeonId)
        .group_by(run::Column::Status)
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let titles = title::Entity::find()
        .select_only()
        .columns([title::Column::Id, title::Column::Name])
        .filter(title::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, String)>()
        .all(db);
    let (dungeons, runs, titles) = tokio::try_join!(dungeons, runs, titles)?;

    let first_ones: HashSet<&str> = dungeons
        .iter()
        .filter_map(|dungeon| dungeon.first_clear_user_id.as_deref())
        .filter(|user_id| !user_id.is_empty())
        .collect();
    let first_ones: Vec<&str> = first_ones.into_iter().collect();
    let first_ones = known_members(db, &member.guild_id, &first_ones, PICTURE).await?;

    let titles: HashMap<String, String> = titles.into_iter().collect();
    let titled = |title_id: Option<&String>| {
        let name = title_id.and_then(|title_id| titles.get(title_id));
        name.map(|name| json!({ "name": name }))
    };
    let mut runs_of: HashMap<String, Runs> = HashMap::new();
    for (dungeon_id, status, count) in runs {
        let known = runs_of.entry(dungeon_id).or_default();
        known.all += count;
        match status.as_str() {
            "COMPLETED" => known.completed += count,
            "DEFEATED" => known.defeated += count,
            _ => {}
        }
    }
    let bosses: Vec<&Monster> = bestiary.shown().filter(|monster| monster.is_boss).collect();
    let by_name: HashMap<&str, &Monster> = bosses
        .iter()
        .map(|boss| (boss.name.as_str(), *boss))
        .collect();

    let shown: Vec<Value> = dungeons
        .iter()
        .map(|dungeon| {
            let floors: Vec<Value> = dungeon
                .boss_names
                .iter()
                .flatten()
                .map(|name| floor(name, by_name.get(name.as_str()).copied()))
                .collect();
            let runs = runs_of.get(&dungeon.id).copied().unwrap_or_default();
            let first = dungeon.first_clear_user_id.as_ref();
            let first = first.filter(|user_id| !user_id.is_empty()).map(|user_id| {
                json!({
                    "userId": user_id,
                    "displayName": first_ones.get(user_id).and_then(Known::name),
                    "at": dungeon.first_clear_at.as_ref().map(iso_date),
                })
            });
            let mut line = whole_row(dungeon);
            line["completionTitle"] = json!(titled(dungeon.completion_title_id.as_ref()));
            line["firstClearTitle"] = json!(titled(dungeon.first_clear_title_id.as_ref()));
            line["floors"] = json!(floors);
            line["runs"] = json!(runs.all);
            line["completions"] = json!(runs.completed);
            line["defeats"] = json!(runs.defeated);
            line["firstClear"] = json!(first);
            line
        })
        .collect();
    let bosses: Vec<Value> = bosses.into_iter().map(offered).collect();
    Ok(Json(json!({
        "dungeons": shown,
        "bosses": bosses,
        "limits": { "floorsMax": MOST_FLOORS, "dungeonsMax": MOST_DUNGEONS },
    }))
    .into_response())
}
