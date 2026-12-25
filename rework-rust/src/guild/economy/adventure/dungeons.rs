//! `GET /economy/dungeons`: the dungeons of the server, floor by floor, and
//! the bosses they may be made of.
use runique::axum::{body::Body, http};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{creatures::bestiary::Bestiary, enter, formulaires::MOST_FLOORS};
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_dungeon::{Column, Entity},
    rpg_dungeon_run as run,
    rpg_monster::Model as Monster,
    rpg_title as title,
};
use guild_core::{access::InGuild, network::data_server};

pub(crate) const MOST_DUNGEONS: u8 = 20;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// How often a dungeon was entered, and how it ended.
#[derive(Clone, Copy, Default)]
struct Runs {
    all: i64,
    completed: i64,
    defeated: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBossChoice<'a> {
    pub name: &'a str,
    pub emoji: &'a str,
    pub level: i32,
    pub health: i32,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub xp_reward: i32,
    pub coin_reward: i32,
    pub enabled: bool,
}

/// A boss as the form of a dungeon offers it. One the server switched off
/// stays playable in a dungeon.
fn boss_choice(boss: &Monster) -> ShownBossChoice<'_> {
    ShownBossChoice {
        name: &boss.name,
        emoji: &boss.emoji,
        level: boss.level,
        health: boss.health,
        attack: boss.attack,
        defense: boss.defense,
        speed: boss.speed,
        xp_reward: boss.xp_reward,
        coin_reward: boss.coin_reward,
        enabled: boss.enabled,
    }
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

#[derive(Serialize)]
pub struct DungeonsAnswer<'a> {
    pub dungeons: Vec<Value>,
    pub bosses: Vec<ShownBossChoice<'a>>,
    pub limits: DungeonsLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DungeonsLimits {
    pub floors_max: usize,
    pub dungeons_max: u8,
}

#[derive(Serialize)]
pub struct ListedDungeon<'a> {
    pub name: &'a str,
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
        name.map(|name| ListedDungeon { name })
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
            let floors: Vec<_> = dungeon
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
    let bosses: Vec<_> = bosses.into_iter().map(boss_choice).collect();
    Ok(Json(DungeonsAnswer {
        dungeons: shown,
        bosses,
        limits: DungeonsLimits {
            floors_max: MOST_FLOORS,
            dungeons_max: MOST_DUNGEONS,
        },
    })
    .into_response())
}
