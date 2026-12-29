//! The steps of a tutoring: its start, the objectives reached, what the tutor reports, and
//! the decision that ends it.
mod decision;
mod objective_reached;
mod opening;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    note,
    tutoring_changes::{LONGEST_TEXT, non_empty_text, refused},
    tutoring_sheet::{Entered, TutoringInPath, answer, enter_tutoring},
};
use base_bot::told::live_updates;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::read_column;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{
    mentor_report::MentorReportType,
    staff_member,
    testing_period::{self as period, TestingPeriodStatus},
};
use guild_core::access::{InGuild, Own};
use guild_staff_file::{Team, report_on_trial};

pub use decision::decide;
pub(super) use decision::{check_length, passed_sent};
pub use objective_reached::note_objective;
pub use opening::create;
pub(super) use opening::open_list;

/// The bot and the plannings open on the server read it again.
pub(super) async fn told(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    live_updates::tell_pages(guild_id, live_updates::PLANNING);
}

/// A tutoring the member coaches; `why` it is refused to the newcomer.
async fn coached(
    db: &ADb,
    member: &InGuild,
    period_id: &str,
    why: &str,
) -> Result<Entered, Failure> {
    let entered = enter_tutoring(db, member, period_id).await?;
    if entered.role.coaches() {
        Ok(entered)
    } else {
        Err(refused(StatusCode::FORBIDDEN, why))
    }
}

fn check_ongoing(tutoring: &period::Model) -> Result<(), Failure> {
    if tutoring.status == TestingPeriodStatus::Ongoing {
        Ok(())
    } else {
        Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_already_ended",
        ))
    }
}

/// The Discord account of the newcomer.
async fn account_of(db: &ADb, tutoring: &period::Model) -> Result<Option<String>, DbErr> {
    let line = (staff_member::Column::Id, tutoring.staff_user_id.as_str());
    read_column::<staff_member::Entity, String>(db, staff_member::Column::UserId, line).await
}

/// `POST /tutoring/periods/{period_id}/reports`: `{ type, content }`.
pub async fn add_report(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let why = "api.tutoring_reports_coaches_only";
    let entered = coached(db, &member, &period_id, why).await?;
    let kind = body.get("type").and_then(Value::as_str);
    let kind: Option<MentorReportType> = kind.and_then(|kind| kind.parse().ok());
    let content = non_empty_text(body.get("content"), LONGEST_TEXT);
    let (Some(kind), Some(content)) = (kind, content) else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_report_incomplete",
        ));
    };
    let details = format!(
        "Tutorat de {} ({}).",
        entered.newcomer_name,
        kind.db_value()
    );
    let team = Team::of(&engine, &member.guild_id).await;
    let author = member.session.user_id.as_str();
    report_on_trial(&team, &entered.tutoring.id, author, kind, &content).await?;

    note(db, &member, "Point d'étape", &details).await;
    told(&engine, &member.guild_id).await;
    let answer = answer(db, &entered).await?;
    Ok((StatusCode::CREATED, answer).into_response())
}
