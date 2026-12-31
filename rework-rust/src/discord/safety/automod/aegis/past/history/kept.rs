//! Where the reading of the old messages is, in the settings of AegisAI: a restart goes on
//! from there.
// Bot: aegisHistory.ts, `planRange`, `readHistory`.
use runique::{
    prelude::{serde_json::json, *},
    tokio::sync::Mutex as Turn,
};

use base_database::db::now;
use entities_protection::{
    aegis_config::{ActiveModel, Entity, Model},
    aegis_hourly_stat as channel_hour,
};

/// Shorter, it isn't a hole: a tick was late, or the bot started again.
const LEAST_HOLE_MS: i64 = 3 * 60_000;
/// The counts are erased past it.
const FURTHEST_MS: i64 = 400 * 86_400_000;

/// As the TypeScript bot writes it.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    /// From and to, in milliseconds; the first is being read.
    pub ranges: Vec<(i64, i64)>,
    /// The channels are read by identifier: all are done up to this one.
    pub done_through: Option<String>,
    /// The channel being read, and the last message read: from the last to the first.
    pub channel_id: Option<String>,
    pub before: Option<String>,
}

impl State {
    fn of(row: &Model) -> Self {
        let kept = row.history_sync.clone();
        kept.and_then(|kept| serde_json::from_value(kept).ok())
            .unwrap_or_default()
    }
}

/// A state is read then written by one at a time.
static TURN: Turn<()> = Turn::const_new(());

/// Notes that all was seen until now, but for the hole there may be. Tells whether there is
/// something to read.
pub async fn move_on(db: &ADb, row: &Model) -> Result<bool, DbErr> {
    let hole = hole_of(db, row).await?;
    let mut changed = ActiveModel {
        guild_id: Set(row.guild_id.clone()),
        analyzed_until: Set(Some(now())),
        ..Default::default()
    };
    let Some(hole) = hole else {
        changed.update(db).await?;
        return Ok(!State::of(row).ranges.is_empty());
    };
    let _turn = TURN.lock().await;
    let mut state = load(db, &row.guild_id).await?;
    state.ranges.push(hole);
    changed.history_sync = Set(Some(json!(state)));
    changed.update(db).await?;
    Ok(true)
}

/// The first time, it ends where the counts start: what follows was counted as it came.
async fn hole_of(db: &ADb, row: &Model) -> Result<Option<(i64, i64)>, DbErr> {
    let now = Utc::now().timestamp_millis();
    let furthest = now - FURTHEST_MS;
    let (from, to) = match row.analyzed_until {
        Some(until) => (Ord::max(until.and_utc().timestamp_millis(), furthest), now),
        None => (
            furthest,
            first_count(db, &row.guild_id).await?.unwrap_or(now),
        ),
    };
    Ok((to - from > LEAST_HOLE_MS).then_some((from, to)))
}

async fn first_count(db: &ADb, guild_id: &str) -> Result<Option<i64>, DbErr> {
    let first = search!(channel_hour::Entity =>
        GuildId eq guild_id, asc DateKey, asc Hour)
    .first(db)
    .await?;
    Ok(first.and_then(|first| {
        let day: NaiveDate = first.date_key.parse().ok()?;
        let at = day.and_hms_opt(u32::try_from(first.hour).ok()?, 0, 0)?;
        Some(at.and_utc().timestamp_millis())
    }))
}

pub async fn load(db: &ADb, guild_id: &str) -> Result<State, DbErr> {
    let row = search!(Entity => GuildId eq guild_id).first(db).await?;
    Ok(row.as_ref().map(State::of).unwrap_or_default())
}

async fn write(db: &ADb, guild_id: &str, state: &State) -> Result<(), DbErr> {
    let changed = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        history_sync: Set(Some(json!(state))),
        ..Default::default()
    };
    changed.update(db).await?;
    Ok(())
}

/// Keeps where the reading is, with the ranges added meanwhile.
pub async fn save(db: &ADb, guild_id: &str, state: &mut State) -> Result<(), DbErr> {
    let _turn = TURN.lock().await;
    let latest = load(db, guild_id).await?;
    state.ranges.truncate(1);
    state.ranges.extend(latest.ranges.into_iter().skip(1));
    write(db, guild_id, state).await
}

/// The first range is read: the next one starts from its first channel.
pub async fn forget_first_range(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    let _turn = TURN.lock().await;
    let ranges = load(db, guild_id).await?.ranges;
    let next = State {
        ranges: ranges.into_iter().skip(1).collect(),
        ..State::default()
    };
    write(db, guild_id, &next).await
}
