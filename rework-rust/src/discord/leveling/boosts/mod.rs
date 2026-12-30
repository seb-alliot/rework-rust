//! The periods when XP is multiplied, for the whole server or for one member: their
//! birthday, say. Two of them at once don't add up, the strongest counts.
pub mod announcements;

use runique::{prelude::*, translation::Lang};

use base_database::{data_server::data_server_of, db::now};
use base_redis::shared_with_bot::{keep, kept_as};
use entities_progression::xp_boost::{Column, Entity};

const KEPT_SECONDS: u64 = 60;

/// Those of a server that aren't over, under the key and in the shape of the TypeScript
/// bot (`xpBoostService.ts`).
fn key(guild_id: &str) -> String {
    format!("guild:{guild_id}:xp_boosts")
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boost {
    pub multiplier: f64,
    starts_at: DateTime<Utc>,
    /// Excluded: it is over at this time.
    pub ends_at: DateTime<Utc>,
    /// Whose it is; the whole server's when `None`.
    pub user_id: Option<String>,
}

#[derive(Default)]
pub struct Boosts(Vec<Boost>);

impl Boosts {
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let key = key(guild_id);
        if let Some(kept) = kept_as::<Vec<Boost>>(engine, &key).await {
            return Ok(Self(kept));
        }
        let db = &engine.db;
        let data_id = data_server_of(db, guild_id, Entity).await;
        let found = search!(Entity => GuildId eq data_id, EndsAt gt now())
            .into_select()
            .select_only()
            .columns([
                Column::Multiplier,
                Column::StartsAt,
                Column::EndsAt,
                Column::UserId,
            ])
            .into_tuple::<(f64, NaiveDateTime, NaiveDateTime, Option<String>)>()
            .all(db)
            .await?;
        let boosts = found
            .into_iter()
            .map(|(multiplier, starts_at, ends_at, user_id)| Boost {
                multiplier,
                starts_at: starts_at.and_utc(),
                ends_at: ends_at.and_utc(),
                user_id,
            });
        let boosts: Vec<Boost> = boosts.collect();
        keep(engine, &key, &boosts, KEPT_SECONDS).await;
        Ok(Self(boosts))
    }

    /// The same, for what goes on without them: a gain isn't lost for a boost.
    pub async fn read_or_none(engine: &AEngine, guild_id: &str) -> Self {
        Self::read(engine, guild_id).await.unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "boosts d'XP illisibles");
            Self::default()
        })
    }

    /// The strongest one running for the member.
    pub fn strongest_for(&self, user_id: &str, now: DateTime<Utc>) -> Option<&Boost> {
        let running = self.0.iter().filter(|boost| {
            let is_theirs = boost.user_id.as_deref().is_none_or(|id| id == user_id);
            is_theirs && boost.starts_at <= now && now < boost.ends_at
        });
        running.reduce(|best, boost| {
            if boost.multiplier > best.multiplier {
                boost
            } else {
                best
            }
        })
    }

    /// What it multiplies a gain by, 1 without any.
    pub fn multiplier_for(&self, user_id: &str, now: DateTime<Utc>) -> f64 {
        let strongest = self.strongest_for(user_id, now);
        strongest.map_or(1.0, |boost| f64::max(1.0, boost.multiplier))
    }
}

/// `1,5` or `1.5`, with two decimals at the most.
pub fn written_multiplier(multiplier: f64, lang: Lang) -> String {
    let written = format!("{multiplier:.2}");
    let written = written.trim_end_matches('0').trim_end_matches('.');
    match lang {
        Lang::Fr => written.replace('.', ","),
        _ => written.to_string(),
    }
}
