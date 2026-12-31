//! `POST /economy/tower/simulate`: climbs played with the tower as it is
//! saved, to see how hard it is. Nothing is written.
use std::{
    sync::{LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::tf,
};

use super::{
    floors_of,
    settings::{TowerRules, of_tower},
};
use crate::{
    creatures::known_monsters::{Bestiary, Creature},
    enter,
};
use base_locks::LockAnyway;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_games::{rpg_monster, rpg_tower_config as tower};
use guild_core::{access::InGuild, network::data_server_of};
use guild_rpg::{
    fighters::{
        classes::{Class, Modifiers, Passive, class},
        learnt_skills::TEACHING_NODES,
    },
    tower::{
        choices::Heat,
        map::Floor,
        numbers::{
            foes::{Foe, FoePool, shape_of},
            skills::TowerSkill,
            stats::{Brought, FourStats, entry_stats},
        },
        rules::ClimbRules,
        simulator::{MOST_RUNS, Simulation},
    },
};

const TOO_MANY: StatusCode = StatusCode::TOO_MANY_REQUESTS;

/// Between two simulations of the same server.
const WAIT: Duration = Duration::from_secs(30);
/// On all the servers together: each one keeps a processor busy.
const MOST_AT_ONCE: usize = 2;

const USUAL_RUNS: f64 = 50.0;
/// What a climb starts with, without any upgrade.
const POTIONS: i32 = 1;

#[derive(Default)]
struct Simulations {
    running: HashSet<String>,
    started: HashMap<String, Instant>,
}

static SIMULATIONS: LazyLock<Mutex<Simulations>> = LazyLock::new(Mutex::default);

fn simulations() -> MutexGuard<'static, Simulations> {
    SIMULATIONS.lock_anyway()
}

/// The simulation of a server, over once it is dropped.
struct Turn {
    guild_id: String,
}

impl Turn {
    fn take(guild_id: &str) -> Result<Self, Failure> {
        let mut known = simulations();
        if known.running.contains(guild_id) {
            return Err(Failure::because(TOO_MANY, "api.tower_simulation_running"));
        }
        known.started.retain(|_, started| started.elapsed() < WAIT);
        if let Some(started) = known.started.get(guild_id) {
            let left = WAIT.saturating_sub(started.elapsed());
            let why = tf("api.tower_simulation_wait", &[left.as_secs_f64().ceil()]);
            return Err(Failure::refused(TOO_MANY, &why));
        }
        if known.running.len() >= MOST_AT_ONCE {
            return Err(Failure::because(TOO_MANY, "api.tower_simulations_busy"));
        }
        known.running.insert(guild_id.to_string());
        known.started.insert(guild_id.to_string(), Instant::now());
        Ok(Self {
            guild_id: guild_id.to_string(),
        })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        simulations().running.remove(&self.guild_id);
    }
}

/// `POST /economy/tower/simulate`: `{ className, runs, skills, heatMask }`.
pub async fn simulate(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let turn = Turn::take(&member.guild_id)?;
    let simulation = prepared(db, &member.guild_id, &body).await?;
    // The turn goes with the climbs: they end even when nobody waits for them.
    let climbs = tokio::task::spawn_blocking(move || {
        let findings = simulation.run();
        drop(turn);
        findings
    });
    let findings = climbs.await.map_err(|error| {
        tracing::error!(%error, "simulation de la Tour interrompue");
        Failure::because(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.tower_simulation_failed",
        )
    })?;
    Ok(Json(findings).into_response())
}

/// A player of the class asked for, with nothing from the game, in front of
/// the tower as it is saved.
async fn prepared(db: &ADb, guild_id: &str, body: &Value) -> Result<Simulation, Failure> {
    let data_id = data_server_of(db, guild_id, rpg_monster::Entity).await;
    let (tower, bestiary) = tokio::try_join!(
        search!(tower::Entity => GuildId eq guild_id).first(db),
        Bestiary::<Creature>::complete(db, &data_id),
    )?;
    let class = class(body.get("className").and_then(Value::as_str));
    let modifiers = class.map_or(Modifiers::NONE, |class| class.modifiers);
    let passive = class.map_or(Passive::NONE, |class| class.passive);
    let has_skills = body.get("skills") == Some(&Value::Bool(true));
    let drawn = tower.as_ref().map(floors_of).unwrap_or_default();
    let settings = of_tower(tower.as_ref());
    // As in JavaScript, zero counts as nothing sent.
    let runs = number(body.get("runs")).filter(|runs| *runs != 0.0);
    let runs = runs.unwrap_or(USUAL_RUNS).trunc();
    let heat = number(body.get("heatMask")).unwrap_or(0.0);
    Ok(Simulation {
        base: entry_stats(&modifiers, &passive, &Brought::default()),
        skills: class
            .filter(|_| has_skills)
            .map(every_skill)
            .unwrap_or_default(),
        potions: POTIONS,
        rules: climb_rules(&settings)?,
        foes: foes(&bestiary),
        drawings: serde_json::from_value::<Vec<Floor>>(serde_json::to_value(&drawn)?)?,
        heat: Heat::of_mask(heat.trunc() as i32),
        kept_when_dead: settings.death_shard_percent,
        runs: runs.clamp(1.0, f64::from(MOST_RUNS)) as i32,
        seed: new_seed(),
    })
}

/// The skills of the class, then those its tree teaches.
fn every_skill(class: &Class) -> Vec<TowerSkill> {
    let taught = TEACHING_NODES
        .iter()
        .filter(|node| node.class_id == class.id)
        .map(|node| &node.skill);
    class
        .skills
        .iter()
        .chain(taught)
        .map(TowerSkill::of)
        .collect()
}

/// The settings in the words of the game: both read the same names.
pub(super) fn climb_rules(settings: &TowerRules<'_>) -> Result<ClimbRules, serde_json::Error> {
    Ok(ClimbRules {
        floor_growth_percent: settings.floor_growth_percent,
        boss_every: settings.boss_every,
        blessing_every: settings.blessing_every,
        max_blessings: settings.max_blessings,
        shards_per_floor: settings.shards_per_floor,
        shards_per_room: settings.shards_per_room,
        merchant: serde_json::from_value(serde_json::to_value(&settings.merchant)?)?,
        floors_after: serde_json::from_value(settings.floors_after.into())?,
        generated_fog: settings.generated_fog,
        floor_modifier: None,
    })
}

/// The creatures drawn at random are those left on; a room may ask for any.
pub(super) fn foes(bestiary: &Bestiary<Creature>) -> FoePool {
    let mut pool = FoePool::default();
    for monster in bestiary.shown() {
        let foe = Foe {
            name: monster.name.clone(),
            emoji: monster.emoji.clone(),
            shape: Some(shape_of(&FourStats {
                attack: f64::from(monster.attack),
                defense: f64::from(monster.defense),
                speed: f64::from(monster.speed),
                max_health: f64::from(monster.health),
            })),
        };
        if monster.enabled {
            let drawn = if monster.is_boss {
                &mut pool.guardians
            } else {
                &mut pool.monsters
            };
            drawn.push(foe.clone());
        }
        pool.by_name.insert(monster.name.clone(), foe);
    }
    pool
}

/// Drawn by the system; without it the same climbs come back each time.
pub(super) fn new_seed() -> i32 {
    let mut drawn = [0_u8; 4];
    if getrandom::fill(&mut drawn).is_err() {
        return 0;
    }
    (u32::from_le_bytes(drawn) % i32::MAX.unsigned_abs()).cast_signed()
}
