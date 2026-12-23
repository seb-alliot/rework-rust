//! `/api/dashboard/guilds/{guild_id}/pulse`: the health of a server, scored
//! each night by the bot on the day just over. The last full day is scored
//! again at each reading, to tell why the score is what it is, and the day
//! under way is shown apart: it compares to no other.
mod alerts;
mod measures;
mod scoring;

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use chrono::NaiveDate;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use self::{
    alerts::Alert,
    scoring::{MODEL_VERSION, Scores, Verdict},
};
use super::{
    ANALYTICS,
    periods::{key, moved, today},
    rounded,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, now},
        format::iso_date,
        response::Failure,
    },
    entities::{
        bump_state,
        pulse_snapshot::{ActiveModel, Column, Entity, Model},
    },
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

const DASHBOARD: &str = "dashboard";
const HISTORY_DAYS: u64 = 30;
/// The days « Recalculer » scores again.
const SCORED_AGAIN_DAYS: i64 = 7;
/// Between two of them: a double click doesn't start two.
const PAUSE: Duration = Duration::from_secs(30);
/// Below, a rank among the others means nothing.
const FEWEST_PEERS: i64 = 8;

/// When each server was last scored again.
static SCORED_AGAIN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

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

    let mut scored = 0;
    for days_ago in (1..=SCORED_AGAIN_DAYS).rev() {
        let date = moved(today(), -days_ago);
        match score_again(db, guild_id, date).await {
            Ok(()) => scored += 1,
            Err(error) => {
                tracing::error!(%error, guild_id, %date, "journée impossible à recalculer");
            }
        }
    }
    forget_server_at_once(&engine, guild_id).await;

    let mut pulse = pulse_of(db, guild_id).await.inspect_err(|_| {
        // Nothing to show for it: it may be asked for again at once.
        scored_again().remove(guild_id);
    })?;
    pulse["recomputedDays"] = json!(scored);
    Ok(Json(pulse).into_response())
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

/// A day, and what its score says.
struct Scored {
    date: NaiveDate,
    verdict: Verdict,
    alerts: Vec<Alert>,
    trend: &'static str,
    trend_delta: i32,
    metrics: Metrics,
}

/// What was counted on a day.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Metrics {
    total_messages: i32,
    total_voice_minutes: i32,
    active_members: i32,
    total_members: i32,
    members_joined: i32,
    members_left: i32,
    sanctions_count: i32,
    tickets_resolved: i32,
    tickets_open: i32,
    channels_healthy: i32,
    channels_unhealthy: i32,
}

async fn scored(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<Scored, DbErr> {
    let read = measures::of_day(db, guild_id, date).await?;
    let (measures, day) = (&read.measures, read.measures.day);
    let verdict = scoring::judge(measures);
    let (trend, trend_delta) = scoring::trend(verdict.scores.score, &read.previous_scores);
    let whole = |count: i64| i32::try_from(count).unwrap_or(i32::MAX);
    Ok(Scored {
        date,
        alerts: alerts::raised(&verdict.scores, measures),
        verdict,
        trend,
        trend_delta,
        metrics: Metrics {
            total_messages: day.messages,
            total_voice_minutes: day.voice_minutes,
            active_members: day.active,
            total_members: day.total_members,
            members_joined: day.joined,
            members_left: day.left,
            sanctions_count: day.sanctions,
            tickets_resolved: whole(measures.tickets_resolved),
            tickets_open: whole(measures.tickets_open),
            channels_healthy: whole(measures.channels_healthy),
            channels_unhealthy: whole(measures.channels_unhealthy),
        },
    })
}

async fn score_again(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<(), DbErr> {
    let Scored {
        verdict,
        alerts,
        trend,
        trend_delta,
        metrics,
        ..
    } = scored(db, guild_id, date).await?;
    let scores = verdict.scores;
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        date_key: Set(key(date)),
        score: Set(scores.score),
        activity_score: Set(scores.activity_score),
        moderation_score: Set(scores.moderation_score),
        growth_score: Set(scores.growth_score),
        engagement_score: Set(scores.engagement_score),
        health_score: Set(scores.health_score),
        total_messages: Set(metrics.total_messages),
        total_voice_minutes: Set(metrics.total_voice_minutes),
        active_members: Set(metrics.active_members),
        total_members: Set(metrics.total_members),
        members_joined: Set(metrics.members_joined),
        members_left: Set(metrics.members_left),
        sanctions_count: Set(metrics.sanctions_count),
        tickets_resolved: Set(metrics.tickets_resolved),
        tickets_open: Set(metrics.tickets_open),
        channels_healthy: Set(metrics.channels_healthy),
        channels_unhealthy: Set(metrics.channels_unhealthy),
        trend: Set(trend.to_string()),
        trend_delta: Set(trend_delta),
        alerts: Set(Some(json!(alerts))),
        model_version: Set(MODEL_VERSION),
        ..Default::default()
    };
    create_or_change(db, row, &[Column::GuildId, Column::DateKey]).await?;
    Ok(())
}

async fn pulse_of(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    let today = today();
    let yesterday = moved(today, -1);
    let history = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_desc(Column::DateKey)
        .limit(HISTORY_DAYS)
        .all(db);
    let (history, bump, last, under_way) = tokio::try_join!(
        history,
        last_bump(db, guild_id),
        scored(db, guild_id, yesterday),
        scored(db, guild_id, today),
    )?;

    let talks =
        |day: &Scored| day.metrics.total_messages > 0 || day.metrics.total_voice_minutes > 0;
    let last_counts = !history.is_empty() || talks(&last) || last.metrics.members_joined > 0;
    let (current, metrics) = if last_counts {
        (shown(&last), last.metrics)
    } else {
        (nothing_on(yesterday), Metrics::default())
    };
    // Its trend and its alerts would only tell what time it is.
    let under_way = talks(&under_way).then(|| {
        let mut day = shown(&under_way);
        day["partial"] = json!(true);
        day["trend"] = json!("STABLE");
        day["trendDelta"] = json!(0);
        day["alerts"] = json!([]);
        day["metrics"] = json!(under_way.metrics);
        day
    });

    let score = last.verdict.scores.score;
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
    Ok(json!({
        "hasData": last_counts || under_way.is_some(),
        "current": current,
        "today": under_way,
        "history": history.iter().rev().map(day_of_history).collect::<Vec<_>>(),
        "metrics": metrics,
        "bumpStatus": bump,
        "benchmark": rank,
        "modelVersion": MODEL_VERSION,
    }))
}

/// A full day as the page shows it.
fn shown(day: &Scored) -> Value {
    let mut shown = json!(day.verdict.scores);
    shown["dateKey"] = json!(key(day.date));
    shown["trend"] = json!(day.trend);
    shown["trendDelta"] = json!(day.trend_delta);
    shown["alerts"] = json!(day.alerts);
    shown["partial"] = json!(false);
    shown["confidence"] = json!(day.verdict.confidence);
    shown["factors"] = json!(day.verdict.factors);
    shown
}

/// A day of a server that has no score yet.
fn nothing_on(date: NaiveDate) -> Value {
    let mut shown = json!(Scores::default());
    shown["dateKey"] = json!(key(date));
    shown["trend"] = json!("STABLE");
    shown["trendDelta"] = json!(0);
    shown["alerts"] = json!([]);
    shown["partial"] = json!(false);
    shown["confidence"] = Value::Null;
    shown["factors"] = json!([]);
    shown
}

fn day_of_history(day: &Model) -> Value {
    json!({
        "dateKey": day.date_key,
        "score": day.score,
        "activityScore": day.activity_score,
        "moderationScore": day.moderation_score,
        "growthScore": day.growth_score,
        "engagementScore": day.engagement_score,
        "healthScore": day.health_score,
        "alerts": day.alerts.as_ref().filter(|alerts| alerts.is_array()).unwrap_or(&json!([])),
        "totalMessages": day.total_messages,
        "totalVoiceMinutes": day.total_voice_minutes,
        "activeMembers": day.active_members,
        "totalMembers": day.total_members,
        "membersJoined": day.members_joined,
        "membersLeft": day.members_left,
        "sanctionsCount": day.sanctions_count,
        "ticketsResolved": day.tickets_resolved,
        "ticketsOpen": day.tickets_open,
        "channelsHealthy": day.channels_healthy,
        "channelsUnhealthy": day.channels_unhealthy,
    })
}

/// The last bump seen, on whichever site, and since when another may be made;
/// `None` when none ever was.
async fn last_bump(db: &ADb, guild_id: &str) -> Result<Option<Value>, DbErr> {
    let bump = bump_state::Entity::find()
        .filter(bump_state::Column::GuildId.eq(guild_id))
        .order_by_desc(bump_state::Column::LastBumpAt)
        .one(db)
        .await?;
    Ok(bump.map(|bump| {
        let waited = now() - bump.next_bump_at;
        json!({
            "provider": bump.provider,
            "providerLabel": bump.provider_label,
            "lastBumpAt": iso_date(&bump.last_bump_at),
            "lastBumpUserId": bump.last_bump_user_id,
            "nextBumpAt": iso_date(&bump.next_bump_at),
            "overdue": waited.num_milliseconds() >= 0,
            "overdueMinutes": waited.num_minutes().max(0),
            "reminderChannelId": bump.last_channel_id,
        })
    }))
}

/// The share of the servers of about the same size, from half to twice the
/// members, that scored less on `date`; equals count for half. Nothing else
/// is said of them.
async fn rank_among_peers(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
    members: i32,
    score: i32,
) -> Result<Option<Value>, DbErr> {
    if members <= 0 {
        return Ok(None);
    }
    let (fewest, most) = ((members / 2).max(1), members.saturating_mul(2));
    let count = || Func::count(Expr::col(Asterisk));
    let below = Condition::all().add(Column::Score.lt(score));
    let equal = Condition::all().add(Column::Score.eq(score));
    let counts: Option<(i64, i64, i64)> = Entity::find()
        .select_only()
        .expr_as(count(), "peers")
        .expr_as(count().filter(below), "below")
        .expr_as(count().filter(equal), "equal_score")
        .filter(Column::DateKey.eq(key(date)))
        .filter(Column::ModelVersion.eq(MODEL_VERSION))
        .filter(Column::TotalMembers.gte(fewest))
        .filter(Column::TotalMembers.lte(most))
        .filter(Column::GuildId.ne(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    let (peers, below, equal) = counts.unwrap_or_default();
    Ok((peers >= FEWEST_PEERS).then(|| {
        let beaten = below as f64 + equal as f64 / 2.0;
        json!({
            "percentile": rounded(100.0 * beaten / peers as f64),
            "peers": peers,
            "minMembers": fewest,
            "maxMembers": most,
        })
    }))
}
