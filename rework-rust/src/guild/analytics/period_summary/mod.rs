//! The figures of a period: activity, moderation, team, arrivals and
//! departures, and who is there now. The bot's `GET /analytics` computes the
//! same (`dashboard/analytics.ts`), with more that needs every member of the
//! server at once: that address stays with the bot, the pages read this.
mod days;
mod members;
mod period;
mod sanctions;
mod team;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use self::{members::Faces, period::Period};
use super::{Asked, enter_to_read, kept_or_read, to_keep};
use crate::{
    activity::activity_heatmap::reading_zone, headcount::live_counts, reading::periods::text_asked,
};
use base::common::web::response::Failure;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 30;
/// The name of who left none, as the bot writes it.
const UNKNOWN: &str = "Inconnu";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummary<'a> {
    pub period: i64,
    pub timezone: &'a str,
    pub live: Value,
    pub totals: ShownPeriodSummaryTotals,
    pub daily_trend: &'a [days::Point],
    pub top_inviters: &'a [Value],
    pub top_moderators: &'a [Value],
    pub top_sanctioned_members: &'a [Value],
    pub recent_sanctions: &'a [Value],
    pub moderation: ShownPeriodSummaryModeration<'a>,
    pub staff: ShownPeriodSummaryStaff,
    pub recruitment_pipeline: Vec<Value>,
    pub staff_performance: &'a [Value],
    pub recent_joins: &'a [Value],
    pub recent_leaves: &'a [Value],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryStaff {
    pub leaderboard: Vec<Value>,
    pub active_absences: u64,
    pub total_staff: usize,
    pub meetings: usize,
    pub avg_meeting_attendance: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryModeration<'a> {
    pub totals: ShownPeriodSummaryModerationTotals,
    pub recent_sanctions: &'a [Value],
    pub active_sanctions: u64,
}

#[derive(Serialize)]
pub struct ShownPeriodSummaryModerationTotals {
    pub warns: usize,
    pub kicks: usize,
    pub bans: usize,
    pub timeouts: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryTotals {
    pub messages: i64,
    pub voice_minutes: i64,
    pub joins: i64,
    pub leaves: i64,
    pub net_growth: i64,
    pub active_days: usize,
    pub sanctions: usize,
    pub warns: usize,
    pub kicks: usize,
    pub bans: usize,
    pub timeouts: usize,
    pub retention_rate: i64,
    pub active_absences: u64,
    pub total_staff: usize,
    pub inactive_members: i64,
    pub avg_tenure_days: i64,
    pub avg_meeting_attendance: f64,
    pub messages_trend: i64,
}

/// Over `period` days, or from `startDate` to `endDate`; the half hours are
/// read in the time zone `tz`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let period = Period::asked(&asked)?;
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    let sent = |name| text_asked(&asked, name).unwrap_or_default();
    // Not the bot's key: this answer lacks what its other readers expect.
    let cache_key = format!(
        "analytics:summary:{guild_id}:{}:{}:{}:{}:{}",
        period.days,
        sent("startDate"),
        sent("endDate"),
        sent("granularity"),
        zone.name(),
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let (days, sanctions, latest, active, team, loyalty, movements, inviters, live) = tokio::try_join!(
            days::curve_of_period(db, guild_id, &period, zone),
            sanctions::given(db, &data_id, &period),
            sanctions::latest(db, &data_id),
            sanctions::active(db, &data_id),
            team::staff_of_period(db, &data_id, &period),
            members::loyalty(db, &data_id, &period),
            members::movements(db, &data_id),
            members::top_inviters(db, guild_id, &period),
            live_counts::counted(&engine, guild_id),
        )?;
        let moderators = sanctions::most_met(sanctions.iter().map(|given| given.moderator()));
        let targets = sanctions::most_met(sanctions.iter().map(|given| given.target()));
        let shown: Vec<&str> = moderators
            .iter()
            .chain(&targets)
            .map(|met| met.user_id)
            .chain(latest.iter().flat_map(sanctions::Latest::people))
            .chain(inviters.iter().map(|(inviter, _)| inviter.as_str()))
            .collect();
        let faces = Faces::of(db, &data_id, &shown).await?;

        let kinds = sanctions::Kinds::of(&sanctions);
        let totals = days::Totals::of(&days, &period);
        let performance = team.performance(&sanctions);
        let recent = sanctions::sanctions_as_json(&latest, &faces);
        let moderators: Vec<_> = moderators
            .iter()
            .map(|met| {
                json!({
                    "userId": met.user_id,
                    "moderatorTag": met.tag,
                    "count": met.count,
                    "avatarUrl": faces.picture(met.user_id),
                })
            })
            .collect();
        let targets: Vec<_> = targets
            .iter()
            .map(|met| {
                json!({
                    "userId": met.user_id,
                    "targetUserId": met.user_id,
                    "targetTag": met.tag,
                    "count": met.count,
                    "avatarUrl": faces.picture(met.user_id),
                })
            })
            .collect();
        let inviters: Vec<_> = inviters
            .iter()
            .map(|(inviter, count)| {
                json!({ "inviterId": inviter, "tag": faces.name(inviter), "count": count })
            })
            .collect();
        to_keep(&ShownPeriodSummary { period: period.days, timezone: zone.name(), live: live.shown(), totals: ShownPeriodSummaryTotals { messages: totals.messages, voice_minutes: totals.voice, joins: totals.joined, leaves: totals.left, net_growth: totals.joined - totals.left, active_days: days.len(), sanctions: sanctions.len(), warns: kinds.warns, kicks: kinds.kicks, bans: kinds.bans, timeouts: kinds.timeouts, retention_rate: loyalty.retention_rate, active_absences: team.absences, total_staff: team.size(), inactive_members: loyalty.inactive, avg_tenure_days: loyalty.average_stay, avg_meeting_attendance: team.attendance, messages_trend: totals.messages_trend }, daily_trend: &days, top_inviters: &inviters, top_moderators: &moderators, top_sanctioned_members: &targets, recent_sanctions: &recent, moderation: ShownPeriodSummaryModeration { totals: ShownPeriodSummaryModerationTotals { warns: kinds.warns, kicks: kinds.kicks, bans: kinds.bans, timeouts: kinds.timeouts }, recent_sanctions: &recent, active_sanctions: active }, staff: ShownPeriodSummaryStaff { leaderboard: team.leaderboard(), active_absences: team.absences, total_staff: team.size(), meetings: team.meetings, avg_meeting_attendance: team.attendance }, recruitment_pipeline: team.pipeline(), staff_performance: &performance, recent_joins: &movements.joined, recent_leaves: &movements.left })
    })
    .await
}
