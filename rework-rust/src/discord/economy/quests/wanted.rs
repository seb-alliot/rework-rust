//! What the quests of a server ask for, asked at every message: kept in Redis for a minute,
//! where the dashboard forgets it when it changes a quest, and here for a few seconds.
use runique::prelude::*;

use base_database::{data_server::data_server_of, db::now};
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{keep, kept_as};
use entities_games::rpg_quest::{Entity, Model};
use guild_progression::quests::Objective;
use guild_quests::rules::read_conditions;

const KEPT_SECONDS: u64 = 60;
const FRESH_FOR: Duration = Duration::from_secs(5);

static KNOWN: LazyLock<ShortMemory<Wanted>> = LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// By objective, whether one of its quests looks at the category of the channel; then the
/// open quests about the days of activity.
type Kept = (HashMap<String, bool>, Vec<String>);

pub struct Wanted {
    objectives: HashMap<String, bool>,
    /// The quests about the days of activity open now, by identifier.
    pub about_days: Vec<String>,
}

impl Wanted {
    pub async fn of(engine: &AEngine, guild_id: &str) -> Result<Arc<Self>, DbErr> {
        KNOWN.recent(guild_id, Self::read(engine, guild_id)).await
    }

    async fn read(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let key = format!("guild:{guild_id}:quest-objectives");
        let kept: Kept = match kept_as(engine, &key).await {
            Some(kept) => kept,
            None => {
                let read = read(&engine.db, guild_id).await?;
                keep(engine, &key, &read, KEPT_SECONDS).await;
                read
            }
        };
        let (objectives, about_days) = kept;
        Ok(Self {
            objectives,
            about_days,
        })
    }

    pub fn has(&self, objective: &Objective) -> bool {
        self.objectives.contains_key(objective.db_value())
    }

    pub fn asks_category(&self, objective: &Objective) -> bool {
        let asks = self.objectives.get(objective.db_value());
        asks.copied().unwrap_or_default()
    }
}

async fn read(db: &ADb, guild_id: &str) -> Result<Kept, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let quests = search!(Entity => GuildId eq data_id, Enabled eq true)
        .all(db)
        .await?;
    let mut objectives = HashMap::new();
    for quest in &quests {
        let conditions = quest.conditions.as_ref().map(read_conditions);
        let asks_category = conditions.is_some_and(|asked| !asked.category_ids.is_empty());
        let name = quest.objective.db_value().to_string();
        *objectives.entry(name).or_insert(false) |= asks_category;
    }
    let about_days = quests
        .into_iter()
        .filter(is_about_days)
        .map(|quest| quest.id);
    Ok((objectives, about_days.collect()))
}

fn is_about_days(quest: &Model) -> bool {
    let now = now();
    matches!(
        quest.objective,
        Objective::ActiveStreak | Objective::ActiveDays
    ) && quest.active_from.is_none_or(|from| from <= now)
        && quest.active_until.is_none_or(|until| until > now)
}
