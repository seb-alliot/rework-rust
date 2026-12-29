//! Scoring the last full day again.
use runique::chrono::NaiveDate;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::{
    alerts,
    measures::{self, Shared},
    scoring,
};
use crate::{
    pulse::{
        alerts::Alert,
        scoring::{MODEL_VERSION, Verdict},
    },
    reading::periods::key,
};
use base_database::db::create_or_change;
use entities_measures::pulse_snapshot::{ActiveModel, Column};

/// The days « Recalculer » scores again.
pub(super) const SCORED_AGAIN_DAYS: i64 = 7;

/// A day, and what its score says.
pub(super) struct Scored {
    pub(super) date: NaiveDate,
    pub(super) verdict: Verdict,
    pub(super) alerts: Vec<Alert>,
    pub(super) trend: &'static str,
    pub(super) trend_delta: i32,
    pub(super) metrics: Metrics,
}

/// What was counted on a day.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Metrics {
    pub(super) total_messages: i32,
    pub(super) total_voice_minutes: i32,
    pub(super) active_members: i32,
    pub(super) total_members: i32,
    pub(super) members_joined: i32,
    pub(super) members_left: i32,
    pub(super) sanctions_count: i32,
    pub(super) tickets_resolved: i32,
    pub(super) tickets_open: i32,
    pub(super) channels_healthy: i32,
    pub(super) channels_unhealthy: i32,
}

pub(super) async fn scored(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
    shared: &Shared,
) -> Result<Scored, DbErr> {
    let read = measures::of_day(db, guild_id, date, shared).await?;
    let (measures, day) = (&read.measures, read.measures.day);
    let verdict = scoring::give_verdict(measures);
    let (trend, trend_delta) = scoring::trend(verdict.scores.score, &read.previous_scores);
    let whole = |count: i64| i32::try_from(count).unwrap_or(i32::MAX);
    Ok(Scored {
        date,
        alerts: alerts::raised_alerts(&verdict.scores, measures),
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

pub(super) async fn score_again(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
    shared: &Shared,
) -> Result<(), DbErr> {
    let Scored {
        verdict,
        alerts,
        trend,
        trend_delta,
        metrics,
        ..
    } = scored(db, guild_id, date, shared).await?;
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
