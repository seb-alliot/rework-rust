//! `/api/dashboard/guilds/{guild_id}/pulse`: the health of a server, scored
//! each night by `discord_analytics` on the day just over. The last full day is scored
//! again at each reading, to tell why the score is what it is, and the day
//! under way is shown apart: it compares to no other.
mod alerts;
mod history;
mod measures;
mod score_of_day;
mod scoring;

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::t,
};

pub use self::scoring::MODEL_VERSION;
use super::ANALYTICS;
use crate::reading::periods::{moved, today};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_measures::pulse_snapshot::Entity;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};
use history::{
    ListedLastBump, ShownDay, ShownDayOfHistory, ShownRankAmongPeers, day_of_history, last_bump,
    rank_among_peers,
};
use measures::shared_by;
use score_of_day::{Metrics, SCORED_AGAIN_DAYS, Scored, score_again, scored};

const DASHBOARD: &str = "dashboard";

const HISTORY_DAYS: u64 = 30;

/// Between two of them: a double click doesn't start two.
const PAUSE: Duration = Duration::from_secs(30);

/// When each server was last scored again.
static SCORED_AGAIN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PulseAnswer {
    has_data: bool,
    current: ShownDay,
    today: Option<ShownDay>,
    /// The oldest day first.
    history: Vec<ShownDayOfHistory>,
    metrics: Metrics,
    bump_status: Option<ListedLastBump>,
    benchmark: Option<ShownRankAmongPeers>,
    model_version: i32,
    /// Said after « Recalculer » only.
    #[serde(skip_serializing_if = "Option::is_none")]
    recomputed_days: Option<u32>,
}

/// `GET /pulse`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let pulse = pulse_of(&engine.db, &member.guild_id).await?;
    Ok(Json(pulse).into_response())
}

/// `POST /pulse/refresh`: scores the last seven full days again, the oldest
/// first since each compares to those before.
pub async fn refresh(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(db, &member).await?;
    if let Some(left) = left_to_wait(guild_id) {
        let why = json!({
            "error": t("api.pulse_refresh_too_soon"),
            "retryAfterMs": u64::try_from(left.as_millis()).unwrap_or(u64::MAX),
        });
        return Err(Failure::Refused(StatusCode::TOO_MANY_REQUESTS, why));
    }

    let today = today();
    let days: Vec<NaiveDate> = (1..=SCORED_AGAIN_DAYS)
        .rev()
        .map(|days_ago| moved(today, -days_ago))
        .collect();
    let scored = score_days(db, guild_id, &days).await;
    forget_server_at_once(&engine, guild_id).await;

    let mut pulse = pulse_of(db, guild_id).await.inspect_err(|_| {
        // Nothing to show for it: it may be asked for again at once.
        scored_again().remove(guild_id);
    })?;
    pulse.recomputed_days = Some(scored);
    Ok(Json(pulse).into_response())
}

/// Scores the `days` of the server again, the oldest first since each compares to those
/// before; how many could be.
pub async fn score_days(db: &ADb, guild_id: &str, days: &[NaiveDate]) -> u32 {
    let (Some(first), Some(last)) = (days.iter().min(), days.iter().max()) else {
        return 0;
    };
    let shared = match shared_by(db, guild_id, (*first, *last)).await {
        Ok(shared) => shared,
        Err(error) => {
            tracing::error!(%error, guild_id, "journées impossibles à recalculer");
            return 0;
        }
    };
    let mut scored = 0;
    for date in days {
        match score_again(db, guild_id, *date, &shared).await {
            Ok(()) => scored += 1,
            Err(error) => {
                tracing::error!(%error, guild_id, %date, "journée impossible à recalculer");
            }
        }
    }
    scored
}

/// The statistics must run, and the home section be open.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of(db, member, ANALYTICS).await?;
    if !member.access.can_manage_settings() && sections.hides(DASHBOARD) {
        return Err(sections::closed(DASHBOARD));
    }
    Ok(())
}

fn scored_again() -> MutexGuard<'static, HashMap<String, Instant>> {
    SCORED_AGAIN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is left of the pause of the server; without any, a new one starts.
fn left_to_wait(guild_id: &str) -> Option<Duration> {
    let mut servers = scored_again();
    servers.retain(|_, at| at.elapsed() < PAUSE);
    if let Some(at) = servers.get(guild_id) {
        return Some(PAUSE.saturating_sub(at.elapsed()));
    }
    servers.insert(guild_id.to_string(), Instant::now());
    None
}

async fn pulse_of(db: &ADb, guild_id: &str) -> Result<PulseAnswer, DbErr> {
    let today = today();
    let yesterday = moved(today, -1);
    let history = search!(Entity => GuildId eq guild_id, desc DateKey)
        .limit(HISTORY_DAYS)
        .all(db);
    let both_days = async {
        let shared = shared_by(db, guild_id, (yesterday, today)).await?;
        tokio::try_join!(
            scored(db, guild_id, yesterday, &shared),
            scored(db, guild_id, today, &shared),
        )
    };
    let (history, bump, (last, under_way)) =
        tokio::try_join!(history, last_bump(db, guild_id), both_days)?;

    let talks =
        |day: &Scored| day.metrics.total_messages > 0 || day.metrics.total_voice_minutes > 0;
    let last_counts = !history.is_empty() || talks(&last) || last.metrics.members_joined > 0;
    let score = last.verdict.scores.score;
    let (current, metrics) = if last_counts {
        let metrics = last.metrics;
        (ShownDay::over(last), metrics)
    } else {
        (ShownDay::without_score(yesterday), Metrics::default())
    };
    let under_way = talks(&under_way).then(|| ShownDay::under_way(under_way));

    let rank = if last_counts {
        rank_among_peers(db, guild_id, yesterday, metrics.total_members, score)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id, "comparaison aux serveurs de même taille impossible");
                None
            })
    } else {
        None
    };
    Ok(PulseAnswer {
        has_data: last_counts || under_way.is_some(),
        current,
        today: under_way,
        history: history.into_iter().rev().map(day_of_history).collect(),
        metrics,
        bump_status: bump,
        benchmark: rank,
        model_version: MODEL_VERSION,
        recomputed_days: None,
    })
}
