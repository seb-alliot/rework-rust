//! What changes one tutoring without touching Discord: its tutor and its
//! aims, its list of missions, the newcomer's logbook, the modules it
//! unlocked, and its removal.
//!
//! Objectives, reports and the final decision grant roles or notify: the bot
//! keeps them.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use super::{
    note,
    ongoing_in_full::shown_log,
    tutoring_sheet::{Entered, Role, TutoringInPath, answer, enter_tutoring},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use entities_settings::dashboard_feature_user_access as granted;
use entities_team::{
    staff_hierarchy as pole, staff_member, testing_period as period, tutoring_log as log,
};
use guild_core::{access::Own, features, modules};
use guild_doing_lists as doing_lists;

const LONGEST_TEXT: usize = 4000;
const LONGEST_GRADE: usize = 80;
const PLANNED_DAYS: (f64, f64) = (1.0, 365.0);
/// What marks a right as granted by a tutoring.
const BY_TUTORING: &str = "TUTORING";

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

fn managers_only() -> Failure {
    refused(StatusCode::FORBIDDEN, "api.tutoring_managers_only")
}

/// A text sent, trimmed and cut to `longest`; `None` when empty or not a text.
pub(super) fn non_empty_text(sent: Option<&Value>, longest: usize) -> Option<String> {
    let text = cut_text(sent?.as_str()?.trim(), longest);
    (!text.is_empty()).then(|| text.to_string())
}

/// `PATCH /tutoring/periods/{period_id}`: the tutor, the planned duration,
/// the pole and grade aimed at, the modules a success unlocks.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    if entered.role != Role::Manager {
        return Err(managers_only());
    }
    let Entered {
        data_id, tutoring, ..
    } = &entered;
    let mut changes = period::ActiveModel {
        id: Set(tutoring.id.clone()),
        ..Default::default()
    };
    let mut changed: Vec<&str> = Vec::new();

    if let Some(sent) = body.get("unlockFeatureKeys") {
        let keys = unlockable(db, &member.guild_id, sent).await?;
        changes.unlock_feature_keys = Set(Some(keys));
        changed.push("unlockFeatureKeys");
    }
    if let Some(sent) = body.get("mentorId") {
        let mentor = match sent.as_str() {
            None if sent.is_null() => None,
            Some("") => None,
            wanted => {
                let found = match wanted {
                    Some(wanted) => {
                        staff_member::Entity::find()
                            .select_only()
                            .column(staff_member::Column::Id)
                            .filter(staff_member::Column::Id.eq(wanted))
                            .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
                            .into_tuple::<String>()
                            .one(db)
                            .await?
                    }
                    None => None,
                };
                match found {
                    Some(mentor) if mentor != tutoring.staff_user_id => Some(mentor),
                    _ => {
                        return Err(refused(
                            StatusCode::BAD_REQUEST,
                            "api.tutoring_mentor_invalid",
                        ));
                    }
                }
            }
        };
        changes.mentor_id = Set(mentor);
        changed.push("mentorId");
    }
    if let Some(sent) = body.get("plannedDurationDays") {
        let days = sent
            .as_f64()
            .filter(|days| days.fract() == 0.0 && (PLANNED_DAYS.0..=PLANNED_DAYS.1).contains(days));
        let Some(days) = days else {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.tutoring_planned_days_invalid",
            ));
        };
        changes.planned_duration_days = Set(days as i32);
        changed.push("plannedDurationDays");
    }
    if let Some(sent) = body.get("targetGrade") {
        changes.target_grade = Set(non_empty_text(Some(sent), LONGEST_GRADE));
        changed.push("targetGrade");
    }
    if let Some(sent) = body.get("hierarchyId") {
        // A pole of another server, or one that is gone, aims at none.
        let aimed = match sent.as_str().filter(|id| !id.is_empty()) {
            Some(wanted) => {
                pole::Entity::find()
                    .select_only()
                    .column(pole::Column::Id)
                    .filter(pole::Column::Id.eq(wanted))
                    .filter(pole::Column::GuildId.eq(data_id.as_str()))
                    .into_tuple::<String>()
                    .one(db)
                    .await?
            }
            None => None,
        };
        changes.hierarchy_id = Set(aimed);
        changed.push("hierarchyId");
    }
    changes.update(db).await?;

    let what = if changed.is_empty() {
        "aucun changement".to_string()
    } else {
        changed.join(", ")
    };
    let details = format!("Tutorat de {} : {what}.", entered.newcomer_name);
    note(db, &member, "Tutorat modifié", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(answer(db, &entered).await?).into_response())
}

/// Among the keys sent, the sections of the server a tutoring may unlock:
/// neither a confidential module nor one withdrawn from the product.
async fn unlockable(db: &ADb, guild_id: &str, sent: &Value) -> Result<Vec<String>, Failure> {
    let Some(sent) = sent.as_array() else {
        return Ok(Vec::new());
    };
    let Some(server) = guild::Entity::find_by_id(guild_id).one(db).await? else {
        return Err(refused(StatusCode::NOT_FOUND, "api.guild_not_found"));
    };
    let (sections, _) = features::of_server(db, &server).await?;
    let is_offered = |key: &str| {
        let is_withdrawn = modules::find(key).is_some_and(|module| module.paused && !module.core);
        !modules::is_restricted(key)
            && !is_withdrawn
            && sections.iter().any(|section| section.key == key)
    };
    let mut keys: Vec<String> = Vec::new();
    for key in sent.iter().filter_map(Value::as_str) {
        if is_offered(key) && !keys.iter().any(|kept| kept == key) {
            keys.push(key.to_string());
        }
    }
    Ok(keys)
}

/// `DELETE /tutoring/periods/{period_id}`: the tutoring and what followed
/// it, not its list of missions.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    if entered.role != Role::Manager {
        return Err(managers_only());
    }
    period::Entity::delete_by_id(entered.tutoring.id.clone())
        .exec(db)
        .await?;

    let details = format!("Tutorat de {}.", entered.newcomer_name);
    note(db, &member, "Suppression tutorat", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /tutoring/periods/{period_id}/missions-board`: opens the list the
/// missions of the tutoring are followed on.
pub async fn open_missions(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    if !entered.role.coaches() {
        return Err(managers_only());
    }
    if entered.tutoring.doing_list_id.is_some() {
        return Err(refused(StatusCode::CONFLICT, "api.tutoring_board_exists"));
    }

    let name = format!("Tutorat · {}", entered.newcomer_name);
    let board = doing_lists::NewBoard {
        name: cut_text(&name, doing_lists::LONGEST_BOARD_NAME).to_string(),
        description: "Missions confiées pendant le tutorat.",
        wanted_keys: [format!("T{}", entered.newcomer_name), "TUTO".to_string()],
        created_by_id: &member.session.user_id,
    };
    let transaction = db.begin().await?;
    let list = doing_lists::open_board(&transaction, &entered.data_id, board).await?;
    period::ActiveModel {
        id: Set(entered.tutoring.id.clone()),
        doing_list_id: Set(Some(list.id)),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;

    let answer = answer(db, &entered).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `POST /tutoring/periods/{period_id}/logs`: an entry of the logbook the
/// newcomer keeps.
pub async fn add_log(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    if entered.role == Role::Mentor {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.tutoring_logbook_is_the_newcomers",
        ));
    }
    let Some(content) = non_empty_text(body.get("content"), LONGEST_TEXT) else {
        return Err(refused(StatusCode::BAD_REQUEST, "api.tutoring_log_empty"));
    };
    let log = log::ActiveModel {
        period_id: Set(entered.tutoring.id.clone()),
        content: Set(content),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let answer = json!({ "log": shown_log(&log) });
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `DELETE /tutoring/periods/{period_id}/grants`: takes back the modules
/// this tutoring unlocked for its newcomer.
pub async fn take_back_modules(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    if entered.role != Role::Manager {
        return Err(managers_only());
    }
    let taken = granted::Entity::delete_many()
        .filter(granted::Column::GuildId.eq(entered.data_id.as_str()))
        .filter(granted::Column::Source.eq(BY_TUTORING))
        .filter(granted::Column::SourceId.eq(entered.tutoring.id.as_str()))
        .exec(db)
        .await?
        .rows_affected;

    let details = format!("Tutorat de {} : {taken} module(s).", entered.newcomer_name);
    note(db, &member, "Droits du tutorat retirés", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true, "count": taken })).into_response())
}
