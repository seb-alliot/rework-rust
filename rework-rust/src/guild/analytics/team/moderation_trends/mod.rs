//! `GET /analytics/insights/moderation`: the sanctions day by day, who gives
//! them, who receives several, and how long their report takes.
mod answers;

pub use answers::{
    ListedModeratorTrend, ListedRepeatOffender, ModerationReport, ModerationReportByType,
    ModerationReportRecidivism, ReportDelay, SanctionTypeTrend,
};
use runique::prelude::*;
use sea_orm::ActiveEnum;

use crate::{
    Asked, enter_paid_analysis, identities_still_there, kept_or_read, median,
    reading::periods::{Range, days_between, each_day, key},
    share, to_keep,
};
use base::{
    common::{web::response::Failure, writing::format::iso_date},
    discord::people::identities::Identity,
};
use entities_sanctions::{
    sanction::{self, SanctionType},
    sanction_report as report,
};
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 300;
const MOST_SANCTIONS: u64 = 50_000;
const MOST_REPORTS: u64 = 20_000;
const SHOWN: usize = 15;
/// Later than this, a report isn't about how fast it was written.
const LATEST_REPORT_SECONDS: f64 = 30.0 * 24.0 * 3600.0;
const TYPES: [SanctionType; 7] = [
    SanctionType::Warn,
    SanctionType::Kick,
    SanctionType::Timeout,
    SanctionType::TempBan,
    SanctionType::Ban,
    SanctionType::Softban,
    SanctionType::Jail,
];

type Given = (
    String,
    SanctionType,
    String,
    Option<String>,
    String,
    Option<String>,
    NaiveDateTime,
);

#[derive(Default)]
struct Moderator<'a> {
    tag: Option<&'a str>,
    count: i64,
    types: HashMap<String, i64>,
}

#[derive(Default)]
struct Offender<'a> {
    count: i64,
    /// Their last sanction, and the name written on it.
    last: Option<(NaiveDateTime, Option<&'a str>)>,
}

/// `GET /analytics/insights/moderation`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:insights:moderation:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let given = |(from, over): (NaiveDateTime, NaiveDateTime)| {
            sanction::Entity::find()
                .select_only()
                .filter(sanction::Column::GuildId.eq(data_id.as_str()))
                .filter(sanction::Column::CreatedAt.gte(from))
                .filter(sanction::Column::CreatedAt.lt(over))
                .filter(sanction::Column::ArchivedAt.is_null())
        };
        let sanctions = given(range.instants())
            .columns([
                sanction::Column::Id,
                sanction::Column::Kind,
                sanction::Column::TargetUserId,
                sanction::Column::TargetTag,
                sanction::Column::ModeratorUserId,
                sanction::Column::ModeratorTag,
                sanction::Column::CreatedAt,
            ])
            .order_by_asc(sanction::Column::CreatedAt)
            .limit(MOST_SANCTIONS)
            .into_tuple::<Given>()
            .all(db);
        // Before, only how many each moderator gave and each member received.
        let counted_before = |by: sanction::Column| {
            given(range.previous_instants())
                .column(by)
                .column_as(sanction::Column::Id.count(), "given")
                .group_by(by)
                .into_tuple::<(String, i64)>()
                .all(db)
        };
        let (from, over) = range.instants();
        let reports = report::Entity::find()
            .select_only()
            .columns([report::Column::SanctionId, report::Column::IncidentAt])
            .filter(report::Column::GuildId.eq(data_id.as_str()))
            .filter(report::Column::CreatedAt.gte(from))
            .filter(report::Column::CreatedAt.lt(over))
            .filter(report::Column::SanctionId.is_not_null())
            .limit(MOST_REPORTS)
            .into_tuple::<(String, NaiveDateTime)>()
            .all(db);
        let (sanctions, by_moderator, by_member, reports) = tokio::try_join!(
            sanctions,
            counted_before(sanction::Column::ModeratorUserId),
            counted_before(sanction::Column::TargetUserId),
            reports,
        )?;

        let days: Vec<String> = each_day(range.start, range.end)
            .into_iter()
            .map(key)
            .collect();
        let mut by_type: HashMap<String, Vec<i64>> = HashMap::new();
        let mut moderators: HashMap<&str, Moderator> = HashMap::new();
        let mut offenders: HashMap<&str, Offender> = HashMap::new();
        let mut given_at: HashMap<&str, NaiveDateTime> = HashMap::new();
        for (id, kind, target, target_tag, moderator, moderator_tag, at) in &sanctions {
            let kind = kind.to_value();
            let daily = by_type
                .entry(kind.clone())
                .or_insert_with(|| vec![0; days.len()]);
            let day = usize::try_from(days_between(range.start, at.date()) - 1).ok();
            if let Some(point) = day.and_then(|day| daily.get_mut(day)) {
                *point += 1;
            }
            let of_moderator = moderators.entry(moderator).or_insert_with(|| Moderator {
                tag: moderator_tag.as_deref(),
                ..Default::default()
            });
            of_moderator.count += 1;
            *of_moderator.types.entry(kind).or_default() += 1;
            // The sanctions come from the oldest to the latest.
            let of_member = offenders.entry(target).or_default();
            of_member.count += 1;
            of_member.last = Some((*at, target_tag.as_deref()));
            given_at.insert(id, *at);
        }

        let total = i64::try_from(sanctions.len()).unwrap_or(0);
        let sanctioned = i64::try_from(offenders.len()).unwrap_or(0);
        let mut moderators: Vec<(&str, Moderator)> = moderators.into_iter().collect();
        moderators.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
        let mut repeated: Vec<(&str, Offender)> = offenders
            .into_iter()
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
        let moderators: Vec<_> = moderators
            .iter()
            .map(|(user_id, moderator)| ListedModeratorTrend {
                user_id,
                name: name_of(&names, user_id, moderator.tag),
                count: moderator.count,
                previous: *(given_before.get(*user_id).unwrap_or(&0)),
                types: &moderator.types,
                share: share(moderator.count, total).unwrap_or(0.0),
            })
            .collect();
        let repeated: Vec<_> = repeated
            .iter()
            .map(|(user_id, offender)| {
                let tag = offender.last.and_then(|(_, tag)| tag);
                ListedRepeatOffender {
                    user_id,
                    name: name_of(&names, user_id, tag),
                    count: offender.count,
                    last: offender.last.map(|(at, _)| iso_date(&at)),
                }
            })
            .collect();
        let series: Vec<_> = TYPES
            .iter()
            .filter_map(|kind| {
                let kind = kind.to_value();
                let values = by_type.get(&kind)?;
                let total: i64 = values.iter().sum();
                (total > 0).then(|| SanctionTypeTrend {
                    kind,
                    total,
                    values,
                })
            })
            .collect();
        let delays: Vec<f64> = reports
            .iter()
            .filter_map(|(sanction_id, incident_at)| {
                let at = given_at.get(sanction_id.as_str())?;
                let seconds = (*at - *incident_at).num_milliseconds() as f64 / 1000.0;
                Some(seconds.max(0.0))
            })
            .filter(|seconds| *seconds < LATEST_REPORT_SECONDS)
            .collect();
        let sanctioned_before = i64::try_from(by_member.len()).unwrap_or(0);
        let repeat_before = by_member.iter().filter(|(_, count)| *count >= 2).count();
        let repeat_before = i64::try_from(repeat_before).unwrap_or(0);
        to_keep(&ModerationReport {
            range: range.shown(),
            total,
            previous_total: total_before,
            by_type: ModerationReportByType {
                dates: days,
                series,
            },
            moderators,
            recidivism: ModerationReportRecidivism {
                sanctioned,
                repeat,
                rate: share(repeat, sanctioned),
                previous_rate: share(repeat_before, sanctioned_before),
                offenders: repeated,
            },
            report_delay: ReportDelay {
                reports: delays.len(),
                median_sec: median(delays),
            },
        })
    })
    .await
}

/// The name of a member, else the one written on their sanction.
fn name_of<'a>(
    names: &'a HashMap<String, Identity>,
    user_id: &str,
    tag: Option<&'a str>,
) -> Option<&'a str> {
    names.get(user_id).map(|known| known.name.as_str()).or(tag)
}
