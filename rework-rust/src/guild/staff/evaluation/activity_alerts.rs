//! `GET /staff/alerts`: for each member of the staff, a progression score and
//! whether their messages fell by half against their usual month. The page of
//! the leadership reads the same at `GET /leadership`.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{DIRECTORY, section_closed};
use base::common::{database::db::now, web::response::Failure};
use entities_team::{
    mentor_report as report, mentor_report::MentorReportType, staff_activity as activity,
    staff_member, staff_warning as warning,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// Everyone starts from this score.
const STARTING_SCORE: i64 = 100;
const PER_WARNING: i64 = 20;
const PER_GOOD_REPORT: i64 = 10;
const PER_BAD_REPORT: i64 = 15;
const GOOD_REPORT: &str = "POSITIVE";
const BAD_REPORT: &str = "NEGATIVE";
/// The days the usual activity is measured over, and the recent ones.
const USUAL_DAYS: i64 = 30;
const RECENT_DAYS: i64 = 7;
/// Below this many messages a day, a quiet week says nothing.
const QUIET_BELOW: f64 = 2.0;

/// `GET /staff/alerts`, for who reads the directory.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    answer(db, &member, &open).await
}

/// `GET /leadership`: the bot closes this path with the section, not with its
/// module.
pub async fn read_for_leadership(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of_any_module(db, &member).await?;
    answer(db, &member, &open).await
}

async fn answer(db: &ADb, member: &InGuild, open: &Sections) -> Result<Response, Failure> {
    if !member.access.can_manage_settings() && !open.rights(DIRECTORY).can_view {
        return Err(section_closed());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let staff: Vec<(String, String)> = staff_member::Entity::find()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .filter(staff_member::Column::GuildId.eq(data_id))
        .into_tuple()
        .all(db)
        .await?;
    if staff.is_empty() {
        return Ok(Json(json!({ "metrics": [] })).into_response());
    }
    let lines: Vec<&str> = staff.iter().map(|(line, _)| line.as_str()).collect();
    let today = now();
    let days = activity::Entity::find()
        .select_only()
        .columns([
            activity::Column::StaffUserId,
            activity::Column::ActivityDate,
            activity::Column::MessageCount,
        ])
        .filter(activity::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(activity::Column::ActivityDate.gte(today - TimeDelta::days(USUAL_DAYS)))
        .into_tuple::<(String, NaiveDateTime, i32)>()
        .all(db);
    let warned = warning::Entity::find()
        .select_only()
        .column(warning::Column::StaffUserId)
        .filter(warning::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(warning::Column::IsActive.eq(true))
        .into_tuple::<String>()
        .all(db);
    // The reports a member wrote, as the bot reads them.
    let reports = report::Entity::find()
        .select_only()
        .columns([report::Column::AuthorId, report::Column::Kind])
        .filter(report::Column::AuthorId.is_in(lines.iter().copied()))
        .into_tuple::<(String, MentorReportType)>()
        .all(db);
    let (days, warned, reports) = tokio::try_join!(days, warned, reports)?;

    let recent_from = today - TimeDelta::days(RECENT_DAYS);
    let metrics: Vec<Value> = staff
        .iter()
        .map(|(line, user_id)| {
            let count = |found: usize| i64::try_from(found).unwrap_or(i64::MAX);
            let warnings = count(warned.iter().filter(|of| *of == line).count());
            let written = |wanted: &str| {
                let of_kind = reports
                    .iter()
                    .filter(|(author, kind)| author == line && kind.db_value() == wanted);
                count(of_kind.count())
            };
            let score = STARTING_SCORE - warnings * PER_WARNING
                + written(GOOD_REPORT) * PER_GOOD_REPORT
                - written(BAD_REPORT) * PER_BAD_REPORT;

            let own_days = || days.iter().filter(|(of, _, _)| of == line);
            let usual: i64 = own_days()
                .map(|(_, _, messages)| i64::from(*messages))
                .sum();
            let recent: i64 = own_days()
                .filter(|(_, day, _)| *day >= recent_from)
                .map(|(_, _, messages)| i64::from(*messages))
                .sum();
            let usual_a_day = usual as f64 / USUAL_DAYS as f64;
            let recent_a_day = recent as f64 / RECENT_DAYS as f64;
            let one_decimal = |mean: f64| (mean * 10.0).round() / 10.0;
            json!({
                "staffUserId": user_id,
                "progressionScore": score.max(0),
                "hasInactivityAlert": usual_a_day > QUIET_BELOW && recent_a_day < usual_a_day * 0.5,
                "avg30d": one_decimal(usual_a_day),
                "avg7d": one_decimal(recent_a_day),
            })
        })
        .collect();
    Ok(Json(json!({ "metrics": metrics })).into_response())
}
