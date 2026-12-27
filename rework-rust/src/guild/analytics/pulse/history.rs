//! The scores of the past days, and the rank among the servers of the same size.
use chrono::NaiveDate;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_orm::Condition;

use super::score_of_day::{Metrics, Scored};
use crate::{
    pulse::{
        alerts::Alert,
        scoring::{Factor, MODEL_VERSION, Scores},
    },
    reading::periods::key,
    rounded,
};
use base_database::db::now;
use base_writing::format::iso_date;
use entities_measures::pulse_snapshot::{Column, Entity, Model};
use entities_progression::bump_state;
use sea_query::{Asterisk, Func};

/// Below, a rank among the others means nothing.
const FEWEST_PEERS: i64 = 8;

/// A day as the page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownDay {
    #[serde(flatten)]
    scores: Scores,
    date_key: String,
    trend: &'static str,
    trend_delta: i32,
    alerts: Vec<Alert>,
    /// Whether the day is still under way.
    partial: bool,
    confidence: Option<i32>,
    factors: Vec<Factor>,
    /// Told of the day under way only.
    #[serde(skip_serializing_if = "Option::is_none")]
    metrics: Option<Metrics>,
}

impl ShownDay {
    /// A full day.
    pub(super) fn over(day: Scored) -> Self {
        Self {
            scores: day.verdict.scores,
            date_key: key(day.date),
            trend: day.trend,
            trend_delta: day.trend_delta,
            alerts: day.alerts,
            partial: false,
            confidence: Some(day.verdict.confidence),
            factors: day.verdict.factors,
            metrics: None,
        }
    }

    /// The day under way: its trend and its alerts would only tell what time it
    /// is.
    pub(super) fn under_way(day: Scored) -> Self {
        let metrics = Some(day.metrics);
        Self {
            trend: "STABLE",
            trend_delta: 0,
            alerts: Vec::new(),
            partial: true,
            metrics,
            ..Self::over(day)
        }
    }

    /// A day of a server that has no score yet.
    pub(super) fn without_score(date: NaiveDate) -> Self {
        Self {
            scores: Scores::default(),
            date_key: key(date),
            trend: "STABLE",
            trend_delta: 0,
            alerts: Vec::new(),
            partial: false,
            confidence: None,
            factors: Vec::new(),
            metrics: None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDayOfHistory {
    pub date_key: String,
    pub score: i32,
    pub activity_score: i32,
    pub moderation_score: i32,
    pub growth_score: i32,
    pub engagement_score: i32,
    pub health_score: i32,
    pub alerts: Value,
    pub total_messages: i32,
    pub total_voice_minutes: i32,
    pub active_members: i32,
    pub total_members: i32,
    pub members_joined: i32,
    pub members_left: i32,
    pub sanctions_count: i32,
    pub tickets_resolved: i32,
    pub tickets_open: i32,
    pub channels_healthy: i32,
    pub channels_unhealthy: i32,
}

pub(super) fn day_of_history(day: Model) -> ShownDayOfHistory {
    ShownDayOfHistory {
        date_key: day.date_key,
        score: day.score,
        activity_score: day.activity_score,
        moderation_score: day.moderation_score,
        growth_score: day.growth_score,
        engagement_score: day.engagement_score,
        health_score: day.health_score,
        alerts: day
            .alerts
            .filter(Value::is_array)
            .unwrap_or_else(|| Value::Array(Vec::new())),
        total_messages: day.total_messages,
        total_voice_minutes: day.total_voice_minutes,
        active_members: day.active_members,
        total_members: day.total_members,
        members_joined: day.members_joined,
        members_left: day.members_left,
        sanctions_count: day.sanctions_count,
        tickets_resolved: day.tickets_resolved,
        tickets_open: day.tickets_open,
        channels_healthy: day.channels_healthy,
        channels_unhealthy: day.channels_unhealthy,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLastBump {
    pub provider: String,
    pub provider_label: String,
    pub last_bump_at: String,
    pub last_bump_user_id: Option<String>,
    pub next_bump_at: String,
    pub overdue: bool,
    pub overdue_minutes: i64,
    pub reminder_channel_id: String,
}

/// The last bump seen, on whichever site, and since when another may be made;
/// `None` when none ever was.
pub(super) async fn last_bump(db: &ADb, guild_id: &str) -> Result<Option<ListedLastBump>, DbErr> {
    let bump = bump_state::Entity::find()
        .filter(bump_state::Column::GuildId.eq(guild_id))
        .order_by_desc(bump_state::Column::LastBumpAt)
        .one(db)
        .await?;
    Ok(bump.map(|bump| {
        let waited = now() - bump.next_bump_at;
        ListedLastBump {
            provider: bump.provider,
            provider_label: bump.provider_label,
            last_bump_at: iso_date(&bump.last_bump_at),
            last_bump_user_id: bump.last_bump_user_id,
            next_bump_at: iso_date(&bump.next_bump_at),
            overdue: waited.num_milliseconds() >= 0,
            overdue_minutes: waited.num_minutes().max(0),
            reminder_channel_id: bump.last_channel_id,
        }
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRankAmongPeers {
    pub percentile: f64,
    pub peers: i64,
    pub min_members: i32,
    pub max_members: i32,
}

/// The share of the servers of about the same size, from half to twice the
/// members, that scored less on `date`; equals count for half. Nothing else
/// is said of them.
pub(super) async fn rank_among_peers(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
    members: i32,
    score: i32,
) -> Result<Option<ShownRankAmongPeers>, DbErr> {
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
        ShownRankAmongPeers {
            percentile: rounded(100.0 * beaten / peers as f64),
            peers,
            min_members: fewest,
            max_members: most,
        }
    }))
}
