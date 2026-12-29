//! What changes the trials outside of the pages of the tutoring:
//! `/api/dashboard/guilds/{guild_id}/testing-periods` and `mentor-reports`.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    TUTORING, staff_line,
    trial_periods::{ShownPeriod, ShownReport},
    tutoring_changes::{managers_only, refused},
    tutoring_sheet::TutoringInPath,
    tutoring_steps::{check_length, passed_sent, told},
};
use base_web::{request::JsonBody, response::Failure};
use entities_team::{mentor_report::MentorReportType, testing_period as period};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use guild_staff_file::{NewTrial, Team, end_trial, open_trial, report_on_trial};

/// Refuses who neither manages the server nor tutors with the right to configure the
/// section. The bot closes these paths with the section, not with its module.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of_any_module(db, member).await?;
    if member.access.can_manage_settings() {
        return Ok(());
    }
    if !sections.rights(TUTORING).can_configure {
        return Err(sections::admins_only());
    }
    let data_id = data_server(db, &member.guild_id).await;
    let line = staff_line(db, &data_id, &member.session.user_id).await?;
    match line {
        Some((_, true)) => Ok(()),
        _ => Err(managers_only()),
    }
}

fn text<'a>(sent: &'a Value, name: &str) -> Option<&'a str> {
    let text = sent.get(name).and_then(Value::as_str);
    text.filter(|text| !text.is_empty())
}

/// The trial `period_id`, when it is one of the server's.
async fn of_server(db: &ADb, guild_id: &str, period_id: &str) -> Result<period::Model, Failure> {
    search!(period::Entity => Id eq period_id, GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.staff_trial_not_found"))
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, "Staff Management", action, details).await;
}

/// `POST /testing-periods`: `{ staffUserId, mentorId? }`, for administrators.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    if !member.access.can_manage_settings() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.tutoring_trial_admins_only",
        ));
    }
    let Some(newcomer) = text(&sent, "staffUserId") else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_newcomer_invalid",
        ));
    };
    let team = Team::of(&engine, &member.guild_id).await;
    let trial = NewTrial {
        member: newcomer,
        mentor: text(&sent, "mentorId"),
        days: NewTrial::USUAL_DAYS,
        target_grade: None,
        pole_id: None,
        unlocks: None,
        is_only_one: false,
    };
    let period = open_trial(&team, trial).await?;
    told(&engine, &member.guild_id).await;
    let answer = json!({ "period": ShownPeriod::from(&period) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /testing-periods/{period_id}`: `{ status, notes?, force? }`.
pub async fn end(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member).await?;
    let has_passed = passed_sent(&sent)?;
    let is_forced = sent.get("force") == Some(&Value::Bool(true));
    let trial = of_server(db, guild_id, &period_id).await?;
    if has_passed {
        let data_id = data_server(db, guild_id).await;
        let whose = (data_id.as_str(), &trial);
        check_length(db, &member, whose, is_forced, StatusCode::FORBIDDEN).await?;
    }
    let team = Team::of(&engine, guild_id).await;
    let notes = sent.get("notes").and_then(Value::as_str);
    let ended = end_trial(&team, &trial.id, has_passed, notes).await?;

    let status = ended.status.db_value();
    let (forced, bypass) = if is_forced {
        (" [FORCÉ]", " (Bypass durée minimum)")
    } else {
        ("", "")
    };
    let action = format!("Fin période de test ({status}){forced}");
    let details = format!("Période de test: {} - {status}{bypass}", ended.id);
    note(db, &member, &action, &details).await;
    told(&engine, guild_id).await;
    Ok(Json(json!({ "period": ShownPeriod::from(&ended) })).into_response())
}

/// `POST /mentor-reports`: `{ testingPeriodId, type, content }`.
pub async fn report(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member).await?;
    let kind: Option<MentorReportType> = text(&sent, "type").and_then(|kind| kind.parse().ok());
    let (Some(period_id), Some(kind), Some(content)) =
        (text(&sent, "testingPeriodId"), kind, text(&sent, "content"))
    else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_report_incomplete",
        ));
    };
    let trial = of_server(db, guild_id, period_id).await?;
    let team = Team::of(&engine, guild_id).await;
    let author = member.session.user_id.as_str();
    let written = report_on_trial(&team, &trial.id, author, kind, content).await?;

    let details = format!("Rapport {}: {}", written.kind.db_value(), trial.id);
    note(db, &member, "Rapport tuteur", &details).await;
    told(&engine, guild_id).await;
    let answer = json!({ "report": ShownReport::from(&written) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
