//! What changes one tutoring without touching Discord: its tutor and its
//! aims, its list of missions, the newcomer's logbook, the modules it
//! unlocked, and its removal. Its steps are in `tutoring_steps`.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{
    note,
    objectives::pole_sent,
    ongoing_in_full::ShownLog,
    tutoring_sheet::{Role, TutoringInPath, answer, enter_tutoring},
    tutoring_steps::open_list,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_settings::dashboard_feature_user_access as granted;
use entities_team::{staff_member, testing_period as period, tutoring_log as log};
use guild_core::{access::Own, features, modules, network::data_server_of};

pub(super) const LONGEST_TEXT: usize = 4000;
pub(super) const LONGEST_GRADE: usize = 80;
const PLANNED_DAYS: (f64, f64) = (1.0, 365.0);
/// What marks a right as granted by a tutoring.
pub(super) const BY_TUTORING: &str = "TUTORING";

pub(super) fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

pub(super) fn managers_only() -> Failure {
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
    let tutoring = &entered.tutoring;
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
        let mentor = mentor_sent(db, &member.guild_id, &tutoring.staff_user_id, sent).await?;
        changes.mentor_id = Set(mentor);
        changed.push("mentorId");
    }
    if let Some(sent) = body.get("plannedDurationDays") {
        let Some(days) = days_sent(sent) else {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.tutoring_planned_days_invalid",
            ));
        };
        changes.planned_duration_days = Set(days);
        changed.push("plannedDurationDays");
    }
    if let Some(sent) = body.get("targetGrade") {
        changes.target_grade = Set(non_empty_text(Some(sent), LONGEST_GRADE));
        changed.push("targetGrade");
    }
    if let Some(sent) = body.get("hierarchyId") {
        let aimed = pole_sent(db, &member.guild_id, Some(sent)).await?;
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
    Ok(answer(db, &entered).await?)
}

/// A whole number of days a tutoring may last.
pub(super) fn days_sent(sent: &Value) -> Option<i32> {
    let days = sent.as_f64().filter(|days| days.fract() == 0.0)?;
    let allowed = (PLANNED_DAYS.0..=PLANNED_DAYS.1).contains(&days);
    allowed.then_some(days as i32)
}

/// The tutor `sent`, none for `null` or an empty text. A newcomer isn't their own.
pub(super) async fn mentor_sent(
    db: &ADb,
    guild_id: &str,
    newcomer: &str,
    sent: &Value,
) -> Result<Option<String>, Failure> {
    let found = match sent.as_str() {
        None if sent.is_null() => return Ok(None),
        Some("") => return Ok(None),
        None => None,
        Some(wanted) => {
            let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
            search!(staff_member::Entity => Id eq wanted, GuildId eq data_id)
                .into_select()
                .select_only()
                .column(staff_member::Column::Id)
                .into_tuple::<String>()
                .one(db)
                .await?
        }
    };
    match found {
        Some(mentor) if mentor != newcomer => Ok(Some(mentor)),
        _ => Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_mentor_invalid",
        )),
    }
}

/// Among the keys sent, the sections of the server a tutoring may unlock:
/// neither a confidential module nor one withdrawn from the product.
pub(super) async fn unlockable(
    db: &ADb,
    guild_id: &str,
    sent: &Value,
) -> Result<Vec<String>, Failure> {
    let Some(sent) = sent.as_array() else {
        return Ok(Vec::new());
    };
    let Some((_, sections, _)) = features::of_server_named(db, guild_id).await? else {
        return Err(refused(StatusCode::NOT_FOUND, "api.guild_not_found"));
    };
    let sections: HashSet<&str> = sections
        .iter()
        .map(|section| section.key.as_ref())
        .collect();
    let is_offered = |key: &str| {
        let is_withdrawn = modules::find(key).is_some_and(|module| module.paused && !module.core);
        !modules::is_restricted(key) && !is_withdrawn && sections.contains(key)
    };
    let mut kept = HashSet::new();
    let sent = sent.iter().filter_map(Value::as_str);
    Ok(sent
        .filter(|key| is_offered(key) && kept.insert(*key))
        .map(str::to_string)
        .collect())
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
    open_list(db, &member, &entered).await?;

    let answer = answer(db, &entered).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, answer).into_response())
}

#[derive(Serialize)]
struct LogAnswer<'a> {
    log: ShownLog<'a>,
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
    let answer = LogAnswer { log: (&log).into() };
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
