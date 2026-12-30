//! `GET /staff/alerts`: for each member of the staff, a progression score and
//! whether their messages fell by half against their usual month. The page of
//! the leadership reads the same at `GET /leadership`.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_query::Func;

use crate::{DIRECTORY, section_closed};
use base_database::db::now;
use base_web::response::Failure;
use entities_team::{
    mentor_report as report, mentor_report::MentorReportType, staff_activity as activity,
    staff_member, staff_warning as warning,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server_of};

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

#[derive(Serialize)]
struct AlertsAnswer<'a> {
    metrics: Vec<Progression<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progression<'a> {
    staff_user_id: &'a str,
    progression_score: i64,
    has_inactivity_alert: bool,
    #[serde(rename = "avg30d")]
    usual_mean: f64,
    #[serde(rename = "avg7d")]
    recent_mean: f64,
}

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

    let data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let staff: Vec<(String, String)> = search!(staff_member::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .into_tuple()
        .all(db)
        .await?;
    if staff.is_empty() {
        return Ok(Json(json!({ "metrics": [] })).into_response());
    }
    let lines: Vec<&str> = staff.iter().map(|(line, _)| line.as_str()).collect();
    let today = now();
    let recent_from = today - TimeDelta::days(RECENT_DAYS);
    let recent_messages = Expr::case(
        activity::Column::ActivityDate.gte(recent_from),
        Expr::col(activity::Column::MessageCount),
    )
    .finally(0);
    // The messages of each member over the whole period, then over its end.
    let sent = activity::Entity::find()
        .select_only()
        .column(activity::Column::StaffUserId)
        .column_as(activity::Column::MessageCount.sum(), "usual")
        .expr_as(Func::sum(recent_messages), "recent")
        .filter(activity::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(activity::Column::ActivityDate.gte(today - TimeDelta::days(USUAL_DAYS)))
        .group_by(activity::Column::StaffUserId)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    let warned = warning::Entity::find()
        .select_only()
        .column(warning::Column::StaffUserId)
        .column_as(warning::Column::Id.count(), "count")
        .filter(warning::Column::StaffUserId.is_in(lines.iter().copied()))
        .filter(warning::Column::IsActive.eq(true))
        .group_by(warning::Column::StaffUserId)
        .into_tuple::<(String, i64)>()
        .all(db);
    // The reports a member wrote, as the bot reads them.
    let reports = report::Entity::find()
        .select_only()
        .columns([report::Column::AuthorId, report::Column::Kind])
        .column_as(report::Column::Id.count(), "count")
        .filter(report::Column::AuthorId.is_in(lines.iter().copied()))
        .group_by(report::Column::AuthorId)
        .group_by(report::Column::Kind)
        .into_tuple::<(String, MentorReportType, i64)>()
        .all(db);
    let (sent, warned, reports) = tokio::try_join!(sent, warned, reports)?;

    let sent: HashMap<String, (i64, i64)> = sent
        .into_iter()
        .map(|(line, usual, recent)| (line, (usual, recent)))
        .collect();
    let warned: HashMap<String, i64> = warned.into_iter().collect();
    let mut points: HashMap<String, i64> = HashMap::new();
    for (author, kind, count) in reports {
        *points.entry(author).or_default() += match kind.db_value() {
            GOOD_REPORT => count * PER_GOOD_REPORT,
            BAD_REPORT => -count * PER_BAD_REPORT,
            _ => 0,
        };
    }

    let one_decimal = |mean: f64| (mean * 10.0).round() / 10.0;
    let metrics = staff
        .iter()
        .map(|(line, user_id)| {
            let warnings = warned.get(line).copied().unwrap_or(0);
            let written = points.get(line).copied().unwrap_or(0);
            let score = STARTING_SCORE - warnings * PER_WARNING + written;
            let (usual, recent) = sent.get(line).copied().unwrap_or_default();
            let usual_a_day = usual as f64 / USUAL_DAYS as f64;
            let recent_a_day = recent as f64 / RECENT_DAYS as f64;
            Progression {
                staff_user_id: user_id,
                progression_score: score.max(0),
                has_inactivity_alert: usual_a_day > QUIET_BELOW && recent_a_day < usual_a_day * 0.5,
                usual_mean: one_decimal(usual_a_day),
                recent_mean: one_decimal(recent_a_day),
            }
        })
        .collect();
    Ok(Json(AlertsAnswer { metrics }).into_response())
}
