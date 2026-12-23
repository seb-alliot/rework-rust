//! `/api/dashboard/guilds/{guild_id}/testing-periods`: the trial periods of
//! the newcomers, with the reports their tutors wrote.
//!
//! Opening and closing a period stay with the bot: it grants Discord roles.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{TUTORING, staff_line};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::{mentor_report as report, testing_period as period},
    guild::{
        absences::{rows, staff_by_id},
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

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
    // Gathered before the query: a closure kept across an `.await` is not
    // general enough for the handler.
    let people: Vec<&str> = periods
        .iter()
        .flat_map(|period| {
            [
                Some(period.staff_user_id.as_str()),
                period.mentor_id.as_deref(),
            ]
        })
        .flatten()
        .chain(reports.iter().map(|report| report.author_id.as_str()))
        .collect();
    let staff = staff_by_id(db, people.into_iter()).await?;

    let periods: Vec<Value> = periods
        .iter()
        .map(|period| {
            let reports: Vec<Value> = reports
                .iter()
                .filter(|report| report.period_id == period.id)
                .map(|report| {
                    let mut shown = shown_report(report);
                    shown["author"] = staff.get(&report.author_id).map(rows::staff_member).into();
                    shown
                })
                .collect();
            let mentor = period.mentor_id.as_ref().and_then(|id| staff.get(id));
            let mut shown = shown_period(period);
            shown["staffMember"] = staff
                .get(&period.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown["mentor"] = mentor.map(rows::staff_member).into();
            shown["reports"] = reports.into();
            shown
        })
        .collect();
    Ok(Json(json!({ "periods": periods })).into_response())
}

pub(in crate::guild) fn shown_period(period: &period::Model) -> Value {
    json!({
        "id": period.id,
        "guildId": period.guild_id,
        "staffUserId": period.staff_user_id,
        "mentorId": period.mentor_id,
        "startDate": iso_date(&period.start_date),
        "endDate": period.end_date.as_ref().map(iso_date),
        "status": period.status.db_value(),
        "plannedDurationDays": period.planned_duration_days,
        "targetGrade": period.target_grade,
        "hierarchyId": period.hierarchy_id,
        "doingListId": period.doing_list_id,
        "unlockFeatureKeys": period.unlock_feature_keys.as_deref().unwrap_or_default(),
        "notes": period.notes,
        "lastReportAt": period.last_report_at.as_ref().map(iso_date),
        "createdAt": iso_date(&period.created_at),
        "updatedAt": iso_date(&period.updated_at),
    })
}

pub(in crate::guild) fn shown_report(report: &report::Model) -> Value {
    json!({
        "id": report.id,
        "testingPeriodId": report.period_id,
        "authorId": report.author_id,
        "type": report.kind.db_value(),
        "content": report.content,
        "createdAt": iso_date(&report.created_at),
    })
}
