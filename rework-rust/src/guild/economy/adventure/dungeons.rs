//! `GET /economy/dungeons`: the dungeons of the server, floor by floor, and
//! the bosses they may be made of.
use runique::axum::{body::Body, http};
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::{
    WithRow,
    creatures::known_monsters::{Bestiary, Creature},
    enter,
    formulaires::MOST_FLOORS,
};
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_dungeon::{Column, Entity, Model},
    rpg_dungeon_run as run, rpg_title as title,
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
fn boss_choice(boss: &Creature) -> ShownBossChoice<'_> {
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
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DungeonFloor<'a> {
    pub boss_name: &'a str,
    pub found: bool,
    pub emoji: Option<&'a str>,
    pub level: Option<i32>,
    pub boss_enabled: Option<bool>,
}

fn floor<'a>(name: &'a str, boss: Option<&&'a Creature>) -> DungeonFloor<'a> {
    DungeonFloor {
        boss_name: name,
        found: boss.is_some(),
        emoji: boss.map(|boss| boss.emoji.as_str()),
        level: boss.map(|boss| boss.level),
        boss_enabled: boss.map(|boss| boss.enabled),
    }
}

#[derive(Serialize)]
pub struct DungeonsAnswer<'a> {
    pub dungeons: Vec<WithRow<ShownDungeon<'a>>>,
    pub bosses: Vec<ShownBossChoice<'a>>,
    pub limits: DungeonsLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DungeonsLimits {
    pub floors_max: usize,
    pub dungeons_max: u8,
}

/// What the page shows of a dungeon besides its columns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDungeon<'a> {
    pub completion_title: Option<GivenTitle<'a>>,
    pub first_clear_title: Option<GivenTitle<'a>>,
    pub floors: Vec<DungeonFloor<'a>>,
    pub runs: i64,
    pub completions: i64,
    pub defeats: i64,
    pub first_clear: Option<FirstClear<'a>>,
}

#[derive(Serialize)]
pub struct GivenTitle<'a> {
    pub name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstClear<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub at: Option<String>,
}

/// Who finished the dungeon first.
fn first_one(dungeon: &Model) -> Option<&str> {
    let user_id = dungeon.first_clear_user_id.as_deref();
    user_id.filter(|user_id| !user_id.is_empty())
}

/// The games of each dungeon, by how they ended.
fn counted(runs: Vec<(String, String, i64)>) -> HashMap<String, Runs> {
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
    runs_of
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
    let (bestiary, dungeons, runs, titles) = tokio::try_join!(
        Bestiary::<Creature>::of_server(db, &data_id),
        dungeons,
        runs,
        titles
    )?;
    if bestiary.shipped().next().is_none() {
        // The bot writes the monsters of its game the first time.
        return Ok(forward_to_bot(request).await);
    }
    let first_ones: HashSet<&str> = dungeons.iter().filter_map(first_one).collect();
    let first_ones: Vec<&str> = first_ones.into_iter().collect();
    let first_ones = known_members(db, &member.guild_id, &first_ones, PICTURE).await?;

    let titles: HashMap<String, String> = titles.into_iter().collect();
    let titled = |title_id: Option<&String>| {
        let name = titles.get(title_id?)?;
        Some(GivenTitle { name })
    };
    let runs_of = counted(runs);
    let bosses: Vec<&Creature> = bestiary.shown().filter(|monster| monster.is_boss).collect();
    let by_name: HashMap<&str, &Creature> = bosses
        .iter()
        .map(|boss| (boss.name.as_str(), *boss))
        .collect();

    let shown: Vec<_> = dungeons
        .iter()
        .map(|dungeon| {
            let floors = dungeon.boss_names.iter().flatten();
            let runs = runs_of.get(&dungeon.id).copied().unwrap_or_default();
            let first = first_one(dungeon).map(|user_id| FirstClear {
                user_id,
                display_name: first_ones.get(user_id).and_then(Known::name),
                at: dungeon.first_clear_at.as_ref().map(iso_date),
            });
            WithRow {
                row: whole_row(dungeon),
                more: ShownDungeon {
                    completion_title: titled(dungeon.completion_title_id.as_ref()),
                    first_clear_title: titled(dungeon.first_clear_title_id.as_ref()),
                    floors: floors
                        .map(|name| floor(name, by_name.get(name.as_str())))
                        .collect(),
                    runs: runs.all,
                    completions: runs.completed,
                    defeats: runs.defeated,
                    first_clear: first,
                },
            }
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
