//! `GET /analytics/insights/moderation`: the sanctions day by day, who gives
//! them, who receives several, and how long their report takes.
mod answers;
mod rows;
mod tally;

pub use answers::{
    ListedModeratorTrend, ListedRepeatOffender, ModerationReport, ModerationReportByType,
    ModerationReportRecidivism, ReportDelay, SanctionTypeTrend,
};
use runique::prelude::*;

use crate::{
    Asked, enter_paid_analysis, identities_still_there, kept_or_read, median,
    reading::periods::{Range, each_day, key},
    share, to_keep,
};
use base_web::response::Failure;
use entities_sanctions::sanction;
use guild_core::{access::InGuild, network::data_server_of};
use rows::{Report, read_rows};
use tally::{Moderator, Offender, Tally};

const KEPT_SECONDS: u64 = 300;
const SHOWN: usize = 15;
/// Later than this, a report isn't about how fast it was written.
const LATEST_REPORT_SECONDS: f64 = 30.0 * 24.0 * 3600.0;

/// `GET /analytics/insights/moderation`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    enter_paid_analysis(&engine.db, &member).await?;
    read_for(&engine, &member.guild_id, &asked).await
}

/// The same, once who asks may read it: a report has no member behind it.
pub(crate) async fn read_for(
    engine: &AEngine,
    guild_id: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let range = Range::asked(asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:insights:moderation:{start}:{end}");
    kept_or_read(engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server_of(db, guild_id, sanction::Entity).await;
        let (sanctions, by_moderator, by_member, reports) = read_rows(db, &data_id, &range).await?;

        let days: Vec<String> = each_day(range.start, range.end)
            .into_iter()
            .map(key)
            .collect();
        let tally = Tally::of(&sanctions, range.start, days.len());

        let total = i64::try_from(sanctions.len()).unwrap_or(0);
        let sanctioned = i64::try_from(tally.offenders.len()).unwrap_or(0);
        let mut moderators: Vec<(&str, &Moderator)> =
            tally.moderators.iter().map(|(id, of)| (*id, of)).collect();
        moderators.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
        let mut repeated: Vec<(&str, &Offender)> = tally
            .offenders
            .iter()
            .map(|(id, of)| (*id, of))
            .filter(|(_, offender)| offender.count >= 2)
            .collect();
        repeated.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
        let repeat = i64::try_from(repeated.len()).unwrap_or(0);
        moderators.truncate(SHOWN);
        repeated.truncate(SHOWN);

        let ids: Vec<&str> = moderators
            .iter()
            .map(|(id, _)| *id)
            .chain(repeated.iter().map(|(id, _)| *id))
            .collect();
        let names = identities_still_there(db, guild_id, &ids).await?;
        let total_before: i64 = by_moderator.iter().map(|(_, count)| count).sum();
        let given_before: HashMap<String, i64> = by_moderator.into_iter().collect();
        let known = |id: &str| names.get(id).map(|known| known.name.as_str());
        let moderators = moderators
            .into_iter()
            .map(|(id, moderator)| {
                let previous = given_before.get(id).copied().unwrap_or(0);
                moderator.shown(id, known(id), previous, total)
            })
            .collect();
        let offenders = repeated
            .into_iter()
            .map(|(id, offender)| offender.shown(id, known(id)))
            .collect();
        let delays = report_delays(&reports, &tally.given_at);
        let sanctioned_before = i64::try_from(by_member.len()).unwrap_or(0);
        let repeat_before = by_member.iter().filter(|(_, count)| *count >= 2).count();
        let repeat_before = i64::try_from(repeat_before).unwrap_or(0);
        to_keep(&ModerationReport {
            range: range.shown(),
            total,
            previous_total: total_before,
            by_type: ModerationReportByType {
                dates: days,
                series: tally.series(),
            },
            moderators,
            recidivism: ModerationReportRecidivism {
                sanctioned,
                repeat,
                rate: share(repeat, sanctioned),
                previous_rate: share(repeat_before, sanctioned_before),
                offenders,
            },
            report_delay: ReportDelay {
                reports: delays.len(),
                median_sec: median(delays),
            },
        })
    })
    .await
}

/// The seconds between what happened and the sanction it brought, for each report.
fn report_delays(reports: &[Report], given_at: &HashMap<&str, NaiveDateTime>) -> Vec<f64> {
    reports
        .iter()
        .filter_map(|(sanction_id, incident_at)| {
            let at = given_at.get(sanction_id.as_str())?;
            let seconds = (*at - *incident_at).num_milliseconds() as f64 / 1000.0;
            Some(seconds.max(0.0))
        })
        .filter(|seconds| *seconds < LATEST_REPORT_SECONDS)
        .collect()
}
