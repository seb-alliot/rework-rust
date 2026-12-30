//! The figures of a period: activity, moderation, team, arrivals and
//! departures, and who is there now. The pages read this; `GET /analytics`
//! (`whole`) adds the rankings, the roles and the tag of the server.
mod answers;
mod days;
mod members;
mod period;
mod sanctions;
mod team;
pub mod whole;

pub use answers::{
    ShownPeriodSummary, ShownPeriodSummaryModeration, ShownPeriodSummaryModerationTotals,
    ShownPeriodSummaryStaff, ShownPeriodSummaryTotals, TopInviter, TopModerator, TopSanctioned,
};
use runique::chrono_tz::Tz;
use runique::{
    prelude::{
        serde_json::{Value, to_value},
        *,
    },
    translation::{current_lang, t},
};
use std::borrow::Cow;

use self::{
    members::Faces,
    period::Period,
    sanctions::{Kinds, Met, most_met},
};
use super::{Asked, enter_to_read, kept_or_read, to_keep};
use crate::{
    activity::activity_heatmap::reading_zone, headcount::live_counts, reading::periods::text_asked,
};
use base_web::response::Failure;
use entities_sanctions::sanction;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};

const KEPT_SECONDS: u64 = 30;

/// The name `known`, or that of who left none.
fn name_or_unknown(known: Option<&str>) -> Cow<'_, str> {
    known.map_or_else(|| t("dashboard.d7_unknown"), Cow::Borrowed)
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
        "analytics:summary:{guild_id}:{}:{}:{}:{}:{}:{}",
        period.days,
        sent("startDate"),
        sent("endDate"),
        sent("granularity"),
        zone.name(),
        current_lang().code(),
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        to_keep(&summary(&engine, guild_id, &data_id, &period, zone).await?)
    })
    .await
}

/// The summary of `period` as it is sent.
async fn summary(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    period: &Period,
    zone: Tz,
) -> Result<Value, Failure> {
    let read = Read::of(engine, guild_id, data_id, period, zone).await?;
    let given = read.sanctions.iter();
    let moderators = most_met(given.clone().map(|given| given.moderator()));
    let targets = most_met(given.map(|given| given.target()));
    let shown: Vec<&str> = moderators
        .iter()
        .chain(&targets)
        .map(|met| met.user_id)
        .chain(read.latest.iter().flat_map(sanctions::Latest::people))
        .chain(read.inviters.iter().map(|(inviter, _)| inviter.as_str()))
        .collect();
    let faces = Faces::of(&engine.db, data_id, &shown).await?;
    let shown = read.shown(period, zone.name(), &faces, (&moderators, &targets));
    Ok(to_value(shown)?)
}

/// All a summary is made from.
struct Read {
    days: Vec<days::Point>,
    sanctions: Vec<sanctions::Given>,
    latest: Vec<sanctions::Latest>,
    /// The sanctions in force, whatever the period.
    active: u64,
    team: team::Team,
    loyalty: members::Loyalty,
    movements: members::Movements,
    inviters: Vec<(String, i64)>,
    live: live_counts::LiveCounts,
}

impl Read {
    async fn of(
        engine: &AEngine,
        guild_id: &str,
        data_id: &str,
        period: &Period,
        zone: Tz,
    ) -> Result<Self, DbErr> {
        let db = &engine.db;
        let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
        let read = tokio::try_join!(
            days::curve_of_period(db, guild_id, period, zone),
            sanctions::given(db, &sanction_data_id, period),
            sanctions::latest(db, &sanction_data_id),
            sanctions::active(db, &sanction_data_id),
            team::staff_of_period(db, guild_id, data_id, period),
            members::loyalty(db, data_id, period),
            members::movements(db, data_id),
            members::top_inviters(db, guild_id, period),
            live_counts::counted(engine, guild_id),
        )?;
        let (days, sanctions, latest, active, team, loyalty, movements, inviters, live) = read;
        Ok(Self {
            days,
            sanctions,
            latest,
            active,
            team,
            loyalty,
            movements,
            inviters,
            live,
        })
    }

    fn shown<'a>(
        &'a self,
        period: &Period,
        timezone: &'a str,
        faces: &'a Faces,
        (moderators, targets): (&[Met<'a>], &[Met<'a>]),
    ) -> ShownPeriodSummary<'a> {
        let team = &self.team;
        let kinds = Kinds::of(&self.sanctions);
        let recent = sanctions::sanctions_as_json(&self.latest, faces);
        let moderators = moderators.iter().map(|met| TopModerator {
            user_id: met.user_id,
            moderator_tag: met.tag.clone(),
            count: met.count,
            avatar_url: faces.picture(met.user_id),
        });
        let targets = targets.iter().map(|met| TopSanctioned {
            user_id: met.user_id,
            target_user_id: met.user_id,
            target_tag: met.tag.clone(),
            count: met.count,
            avatar_url: faces.picture(met.user_id),
        });
        let inviters = self.inviters.iter().map(|(inviter, count)| TopInviter {
            inviter_id: inviter,
            tag: faces.name(inviter),
            count: *count,
        });
        ShownPeriodSummary {
            period: period.days,
            timezone,
            live: self.live.shown(),
            totals: self.totals(period, &kinds),
            daily_trend: &self.days,
            top_inviters: inviters.collect(),
            top_moderators: moderators.collect(),
            top_sanctioned_members: targets.collect(),
            recent_sanctions: recent.clone(),
            moderation: ShownPeriodSummaryModeration {
                totals: ShownPeriodSummaryModerationTotals {
                    warns: kinds.warns,
                    kicks: kinds.kicks,
                    bans: kinds.bans,
                    timeouts: kinds.timeouts,
                },
                recent_sanctions: recent,
                active_sanctions: self.active,
            },
            staff: ShownPeriodSummaryStaff {
                leaderboard: team.leaderboard(),
                active_absences: team.absences,
                total_staff: team.size(),
                meetings: team.meetings,
                avg_meeting_attendance: team.attendance,
            },
            recruitment_pipeline: team.pipeline(),
            staff_performance: team.performance(&self.sanctions),
            recent_joins: &self.movements.joined,
            recent_leaves: &self.movements.left,
        }
    }

    fn totals(&self, period: &Period, kinds: &Kinds) -> ShownPeriodSummaryTotals {
        let totals = days::Totals::of(&self.days, period);
        ShownPeriodSummaryTotals {
            messages: totals.messages,
            voice_minutes: totals.voice,
            joins: totals.joined,
            leaves: totals.left,
            net_growth: totals.joined - totals.left,
            active_days: self.days.len(),
            sanctions: self.sanctions.len(),
            warns: kinds.warns,
            kicks: kinds.kicks,
            bans: kinds.bans,
            timeouts: kinds.timeouts,
            retention_rate: self.loyalty.retention_rate,
            active_absences: self.team.absences,
            total_staff: self.team.size(),
            inactive_members: self.loyalty.inactive,
            avg_tenure_days: self.loyalty.average_stay,
            avg_meeting_attendance: self.team.attendance,
            messages_trend: totals.messages_trend,
        }
    }
}
