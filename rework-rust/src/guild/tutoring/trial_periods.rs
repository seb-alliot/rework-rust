//! `/api/dashboard/guilds/{guild_id}/testing-periods`: the trial periods of
//! the newcomers, with the reports their tutors wrote.
//!
//! Opening and closing a period stay with the bot: it grants Discord roles.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{TUTORING, by_owner, staff_line};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{mentor_report as report, staff_member, testing_period as period};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
    staff_rows::{StaffMember, staff_by_id},
};

#[derive(Serialize)]
struct PeriodsAnswer<'a> {
    periods: Vec<PeriodInFull<'a>>,
}

/// `GET /testing-periods`: every period of the server, the latest first, for
/// administrators and tutors.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    // The bot closes this path with the Tutoring section, not with its module.
    let rights = Sections::of_any_module(db, &member).await?.rights(TUTORING);
    let is_admin = member.access.can_manage_settings();
    if !is_admin && !rights.can_view {
        return Err(sections::closed(TUTORING));
    }
    if !is_admin {
        let data_id = data_server(db, &member.guild_id).await;
        let line = staff_line(db, &data_id, &member.session.user_id).await?;
        if !line.is_some_and(|(_, is_tutor)| is_tutor) {
            let why = t("api.tutoring_managers_only");
            return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
    }

    // The periods stay with their own server, even inside a network.
    let periods = period::Entity::find()
        .filter(period::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(period::Column::CreatedAt)
        .all(db)
        .await?;
    if periods.is_empty() {
        return Ok(Json(json!({ "periods": [] })).into_response());
    }
    let reports = report::Entity::find()
        .filter(report::Column::PeriodId.is_in(periods.iter().map(|period| period.id.as_str())))
        .order_by_desc(report::Column::CreatedAt)
        .all(db)
        .await?;
    let staff = staff_by_id(db, people_of(&periods, &reports).into_iter()).await?;
    let periods = periods_in_full(&periods, &reports, &staff);
    Ok(Json(PeriodsAnswer { periods }).into_response())
}

/// The lines of the staff these periods and their reports name.
pub fn people_of<'a>(periods: &'a [period::Model], reports: &'a [report::Model]) -> Vec<&'a str> {
    periods
        .iter()
        .flat_map(|period| {
            [
                Some(period.staff_user_id.as_str()),
                period.mentor_id.as_deref(),
            ]
        })
        .flatten()
        .chain(reports.iter().map(|report| report.author_id.as_str()))
        .collect()
}

/// A period with the newcomer, their tutor and the reports.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodInFull<'a> {
    #[serde(flatten)]
    period: ShownPeriod<'a>,
    staff_member: Option<StaffMember<'a>>,
    mentor: Option<StaffMember<'a>>,
    reports: Vec<SignedReport<'a>>,
}

#[derive(Serialize)]
struct SignedReport<'a> {
    #[serde(flatten)]
    report: ShownReport<'a>,
    author: Option<StaffMember<'a>>,
}

/// Each of the `periods` with its `reports`, and the `staff` they name.
pub fn periods_in_full<'a>(
    periods: &'a [period::Model],
    reports: &'a [report::Model],
    staff: &'a HashMap<String, staff_member::Model>,
) -> Vec<PeriodInFull<'a>> {
    let member = |id: &str| staff.get(id).map(StaffMember::from);
    let mut reports = by_owner(reports, |report| &report.period_id);
    periods
        .iter()
        .map(|period| {
            let reports = reports.remove(period.id.as_str()).unwrap_or_default();
            PeriodInFull {
                staff_member: member(&period.staff_user_id),
                mentor: period.mentor_id.as_deref().and_then(member),
                reports: reports
                    .into_iter()
                    .map(|report| SignedReport {
                        report: report.into(),
                        author: member(&report.author_id),
                    })
                    .collect(),
                period: period.into(),
            }
        })
        .collect()
}

/// A period, without the people it names.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriod<'a> {
    id: &'a str,
    guild_id: &'a str,
    staff_user_id: &'a str,
    mentor_id: Option<&'a str>,
    start_date: IsoDate,
    end_date: Option<IsoDate>,
    status: &'static str,
    planned_duration_days: i32,
    target_grade: Option<&'a str>,
    hierarchy_id: Option<&'a str>,
    doing_list_id: Option<&'a str>,
    unlock_feature_keys: &'a [String],
    notes: Option<&'a str>,
    last_report_at: Option<IsoDate>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a period::Model> for ShownPeriod<'a> {
    fn from(period: &'a period::Model) -> Self {
        Self {
            id: &period.id,
            guild_id: &period.guild_id,
            staff_user_id: &period.staff_user_id,
            mentor_id: period.mentor_id.as_deref(),
            start_date: IsoDate(period.start_date),
            end_date: period.end_date.map(IsoDate),
            status: period.status.db_value(),
            planned_duration_days: period.planned_duration_days,
            target_grade: period.target_grade.as_deref(),
            hierarchy_id: period.hierarchy_id.as_deref(),
            doing_list_id: period.doing_list_id.as_deref(),
            unlock_feature_keys: period.unlock_feature_keys.as_deref().unwrap_or_default(),
            notes: period.notes.as_deref(),
            last_report_at: period.last_report_at.map(IsoDate),
            created_at: IsoDate(period.created_at),
            updated_at: IsoDate(period.updated_at),
        }
    }
}

/// A report, without who wrote it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReport<'a> {
    id: &'a str,
    testing_period_id: &'a str,
    author_id: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    content: &'a str,
    created_at: IsoDate,
}

impl<'a> From<&'a report::Model> for ShownReport<'a> {
    fn from(report: &'a report::Model) -> Self {
        Self {
            id: &report.id,
            testing_period_id: &report.period_id,
            author_id: &report.author_id,
            kind: report.kind.db_value(),
            content: &report.content,
            created_at: IsoDate(report.created_at),
        }
    }
}
