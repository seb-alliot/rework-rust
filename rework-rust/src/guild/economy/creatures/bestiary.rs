//! `GET /economy/monsters`: the monsters of the server, how its players fare
//! against them, and who beat each one first.
//!
//! The shipped monsters belong to no server. A server changing one writes
//! its own under the same name, which hides the original.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use crate::{
    enter,
    formulaires::drops_in,
    game_settings::{
        difficulty_scale::{STATISTICS, rounded},
        settings,
    },
};
use base::{
    common::{
        database::{db::now, whole_row::whole_row},
        web::response::Failure,
        writing::format::iso_date,
    },
    discord::people::present_members::{Known, known_members},
};
use entities_games::{
    rpg_battle as battle,
    rpg_monster::{Column, Entity, Model},
    rpg_monster_first_kill as first_kill,
};
use guild_core::{access::InGuild, network::data_server};

/// The days of battles the page counts.
const DAYS_COUNTED: i64 = 30;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// The monsters of a server and the shipped ones, by level then by name.
pub(crate) struct Bestiary(Vec<Model>);

impl Bestiary {
    pub(crate) async fn of_server(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let monsters = Entity::find()
            .filter(
                Condition::any()
                    .add(Column::GuildId.is_null())
                    .add(Column::GuildId.eq(data_id)),
            )
            .order_by_asc(Column::Level)
            .order_by_asc(Column::Name)
            .all(db)
            .await?;
        Ok(Self(monsters))
    }

    /// The shipped monsters, those the server rewrote included.
    pub(crate) fn shipped(&self) -> impl Iterator<Item = &Model> {
        self.0.iter().filter(|monster| monster.guild_id.is_none())
    }

    /// The monsters the server plays with, those it switched off included.
    pub(crate) fn shown(&self) -> impl Iterator<Item = &Model> {
        let rewritten: HashSet<&str> = self
            .0
            .iter()
            .filter(|monster| monster.guild_id.is_some())
            .map(|monster| monster.name.as_str())
            .collect();
        self.0.iter().filter(move |monster| {
            monster.guild_id.is_some() || !rewritten.contains(monster.name.as_str())
        })
    }
}

/// What rounding twice may move a value by.
const TOLERANCE: f64 = 0.03;

/// Whether `monster` left the statistics `shipped` has at `difficulty`.
// Bot: rpgDifficultyService.ts, `findDifficultyDrift`.
fn was_changed(monster: &Model, shipped: &Model, difficulty: &str) -> bool {
    STATISTICS.iter().any(|statistic| {
        let factor = statistic.factors.at(difficulty, shipped.level);
        let (least, most) = statistic.limits;
        let of = statistic.of;
        let expected = rounded(f64::from(of(shipped)) * factor).clamp(least, most);
        let margin = f64::max(1.0, rounded(expected * TOLERANCE));
        (f64::from(of(monster)) - expected).abs() > margin
    })
}

/// Battles fought, and won.
#[derive(Clone, Copy, Default, Serialize)]
pub struct Battles {
    battles: i64,
    wins: i64,
}

/// The battles needed before advising anything, and the shares of victories
/// from which the game is too easy, or too hard.
const ENOUGH_BATTLES: i64 = 10;
const TOO_EASY_FROM: f64 = 0.85;
const TOO_HARD_UNTIL: f64 = 0.45;

impl Battles {
    /// The difficulty that would suit the players, `None` before they fought
    /// enough.
    // Bot: rpgDifficultyPolicy.ts, `recommendDifficulty`.
    fn advice(self) -> Option<&'static str> {
        if self.battles < ENOUGH_BATTLES {
            return None;
        }
        let won = self.wins as f64 / self.battles as f64;
        Some(if won >= TOO_EASY_FROM {
            "HARD"
        } else if won <= TOO_HARD_UNTIL {
            "EASY"
        } else {
            "NORMAL"
        })
    }
}

/// The latest battles by the name of the monster: a server rewriting a monster
/// gives it another identifier, and keeps its battles.
async fn battles_of(db: &ADb, data_id: &str) -> Result<HashMap<String, Battles>, DbErr> {
    let fought: Vec<(String, bool, i64)> = battle::Entity::find()
        .select_only()
        .column(battle::Column::MonsterName)
        .column(battle::Column::Won)
        .column_as(battle::Column::Id.count(), "fought")
        .filter(battle::Column::GuildId.eq(data_id))
        .filter(battle::Column::CreatedAt.gte(now() - TimeDelta::days(DAYS_COUNTED)))
        .group_by(battle::Column::MonsterName)
        .group_by(battle::Column::Won)
        .into_tuple()
        .all(db)
        .await?;
    let mut by_name: HashMap<String, Battles> = HashMap::new();
    for (name, won, count) in fought {
        let known = by_name.entry(name).or_default();
        known.battles += count;
        if won {
            known.wins += count;
        }
    }
    Ok(by_name)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BestiaryAnswer<'a> {
    pub monsters: Vec<Value>,
    pub battle_stats_days: i64,
    pub samples: BestiarySamples,
    pub recommendations: BestiaryRecommendations<'a>,
}

#[derive(Serialize)]
pub struct BestiaryRecommendations<'a> {
    pub boss: Option<&'a str>,
    pub monster: Option<&'a str>,
}

#[derive(Serialize)]
pub struct BestiarySamples {
    pub boss: Battles,
    pub monster: Battles,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDiscoverer<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub at: String,
}

/// `GET /economy/monsters`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let first_kills = first_kill::Entity::find()
        .filter(first_kill::Column::GuildId.eq(data_id.as_str()))
        .all(db);
    let (bestiary, settings, battles, first_kills) = tokio::try_join!(
        Bestiary::of_server(db, &data_id),
        settings::of_server(db, &data_id),
        battles_of(db, &data_id),
        first_kills,
    )?;
    let first_kills: HashMap<&str, &first_kill::Model> = first_kills
        .iter()
        .map(|kill| (kill.monster_name.as_str(), kill))
        .collect();
    let monsters: Vec<&Model> = bestiary.shown().collect();
    let winners: HashSet<&str> = monsters
        .iter()
        .filter_map(|monster| first_kills.get(monster.name.as_str()))
        .map(|kill| kill.user_id.as_str())
        .collect();
    let winners: Vec<&str> = winners.into_iter().collect();
    let winners = known_members(db, &member.guild_id, &winners, PICTURE).await?;

    let shipped: HashMap<&str, &Model> = bestiary
        .shipped()
        .map(|monster| (monster.name.as_str(), monster))
        .collect();
    let (mut of_bosses, mut of_others) = (Battles::default(), Battles::default());
    let mut shown: Vec<Value> = Vec::with_capacity(monsters.len());
    for monster in monsters {
        let name = monster.name.as_str();
        let fought = battles.get(name).copied().unwrap_or_default();
        let (sample, difficulty) = if monster.is_boss {
            (&mut of_bosses, &settings.boss_difficulty)
        } else {
            (&mut of_others, &settings.monster_difficulty)
        };
        sample.battles += fought.battles;
        sample.wins += fought.wins;

        let is_of_server = monster.guild_id.is_some();
        // Only a rewritten monster has an original to be compared to.
        let original = shipped.get(name).filter(|_| is_of_server);
        let first = first_kills.get(name).map(|kill| ListedDiscoverer {
            user_id: &kill.user_id,
            display_name: winners.get(&kill.user_id).and_then(Known::name),
            at: iso_date(&kill.created_at),
        });
        let mut line = whole_row(monster);
        line["scope"] = json!(if is_of_server { "GUILD" } else { "GLOBAL" });
        line["overridesGlobal"] = json!(original.is_some());
        line["drops"] = json!(drops_in(&monster.drops));
        line["battles"] = json!(fought);
        line["offDifficulty"] =
            json!(original.map(|original| was_changed(monster, original, difficulty)));
        line["firstKill"] = json!(first);
        shown.push(line);
    }
    Ok(Json(BestiaryAnswer {
        monsters: shown,
        battle_stats_days: DAYS_COUNTED,
        samples: BestiarySamples {
            boss: of_bosses,
            monster: of_others,
        },
        recommendations: BestiaryRecommendations {
            boss: of_bosses.advice(),
            monster: of_others.advice(),
        },
    })
    .into_response())
}
