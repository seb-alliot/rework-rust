//! `POST /wellbeing/break-glass`, `…/{log_id}/decide` and `…/{log_id}/end`: the cases
//! opened to a director in an emergency, for a short time and never in secret.
// Bot: wellbeingAccessPolicy.ts, « Accès d'urgence ».
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use super::emergency_accesses::ShownAccess;
use crate::{Cell, alerts, closed, refused};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{IsoDate, is_discord_id, iso_date},
    sent_values::{cut_text, length, text},
};
use entities_support::{
    wellbeing_break_glass_log::{ActiveModel, Entity, Model},
    wellbeing_case as case,
};
use guild_core::access::Own;

/// How long the cases stay open.
const OPEN_HOURS: i64 = 2;
/// How long someone else has to agree.
const REQUEST_HOURS: i64 = 24;
const SHORTEST_REASON: usize = 8;

const PENDING: &str = "PENDING";
const APPROVED: &str = "APPROVED";
const ACTION: &str = "Break-glass Cellule de suivi";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AskedAnswer<'a> {
    ok: bool,
    /// Whether someone else must agree first.
    pending: bool,
    expires_at: IsoDate,
    log: ShownAccess<'a>,
}

/// `POST /wellbeing/break-glass`: `{ reason, caseId?, subjectUserId? }`.
pub async fn ask(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_director {
        return Err(closed("api.wellbeing_emergency_direction_only"));
    }
    let config = cell.config.as_ref();
    let reason = cut_text(text(sent.get("reason")), 500);
    let needs_reason = config.is_none_or(|config| config.require_reason);
    if needs_reason && length(reason) < SHORTEST_REASON {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.wellbeing_emergency_reason_required",
        ));
    }
    let reason = if reason.is_empty() {
        "Enquête interne (sans motif requis)"
    } else {
        reason
    };
    let pending = config.is_some_and(|config| config.break_glass_approval);
    let (status, hours) = if pending {
        (PENDING, REQUEST_HOURS)
    } else {
        (APPROVED, OPEN_HOURS)
    };
    let subject = cut_text(text(sent.get("subjectUserId")), 20);
    let asked = ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        actor_id: Set(cell.user_id().to_owned()),
        actor_name: Set(cell.user_name().to_owned()),
        case_id: Set(case_of_server(&engine, &cell, sent.get("caseId")).await?),
        subject_user_id: Set(is_discord_id(subject).then(|| subject.to_owned())),
        reason: Set(reason.to_owned()),
        status: Set(status.to_owned()),
        expires_at: Set(now() + TimeDelta::hours(hours)),
        ..Default::default()
    };
    let log = asked.insert(db).await?;

    let only = log.subject_user_id.as_ref();
    let only = only.map_or_else(String::new, |id| format!(" — limité au membre {id}"));
    let ends_at = iso_date(&log.expires_at);
    let details = if pending {
        format!("Accès exceptionnel demandé, en attente de validation{only} — Motif : {reason}")
    } else {
        format!("Accès exceptionnel activé jusqu'à {ends_at}{only} — Motif : {reason}")
    };
    cell.noted(&engine, "Sécurité", ACTION, &details).await;
    let name = if pending {
        "alert_break_glass_requested"
    } else {
        "alert_break_glass_activated"
    };
    let (actor, until) = (alerts::mention(cell.user_id()), until(&log));
    let values = [("actor", &*actor), ("until", &*until), ("reason", reason)];
    let text = alerts::text_of(name, &values);
    cell.tell(db, alerts::BREAK_GLASS, text, Vec::new());

    let answer = AskedAnswer {
        ok: true,
        pending,
        expires_at: IsoDate(log.expires_at),
        log: (&log).into(),
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// The case sent when it is of the server: an unknown one isn't written down.
async fn case_of_server(
    engine: &AEngine,
    cell: &Cell,
    sent: Option<&Value>,
) -> Result<Option<String>, DbErr> {
    let id = cut_text(text(sent), 64);
    if id.is_empty() {
        return Ok(None);
    }
    let known = search!(case::Entity => Id eq id, GuildId eq cell.guild_id())
        .count(&engine.db)
        .await?;
    Ok((known > 0).then(|| id.to_owned()))
}

/// When the access ends, as the alerts say it, after a space.
fn until(log: &Model) -> String {
    let ends_at = log.expires_at.and_utc().timestamp().to_string();
    format!(" {}", alerts::text_of("alert_until", &[("ts", &ends_at)]))
}

#[derive(Deserialize)]
pub struct LogInPath {
    log_id: String,
}

/// The access `id` of the server, locked until the end of `transaction`: two decisions at
/// once don't both count.
async fn locked(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    id: &str,
    unknown: &str,
) -> Result<Model, Failure> {
    search!(Entity => Id eq id, GuildId eq cell.guild_id())
        .into_select()
        .lock_exclusive()
        .one(transaction)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, unknown))
}

fn answer(log: &Model) -> Response {
    Json(json!({ "log": ShownAccess::from(log) })).into_response()
}

/// `POST /wellbeing/break-glass/{log_id}/decide`: `{ approve }`, by someone else of the
/// direction or of the cell.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LogInPath { log_id }): Path<LogInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;

    let transaction = db.begin().await?;
    let unknown = "api.wellbeing_emergency_request_not_found";
    let log = locked(&transaction, &cell, &log_id, unknown).await?;
    if !cell.is_director && !cell.is_in_team {
        return Err(closed("api.wellbeing_emergency_deciders_only"));
    }
    if log.actor_id == cell.user_id() {
        return Err(closed("api.wellbeing_emergency_by_another"));
    }
    let now = now();
    if log.status != PENDING || log.expires_at <= now {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.wellbeing_emergency_decided",
        ));
    }
    let approves = sent.get("approve") == Some(&Value::Bool(true));
    let (status, expires_at) = if approves {
        (APPROVED, now + TimeDelta::hours(OPEN_HOURS))
    } else {
        ("REJECTED", now)
    };
    let decided = ActiveModel {
        id: Set(log.id),
        status: Set(status.to_owned()),
        approved_by_id: Set(Some(cell.user_id().to_owned())),
        approved_by_name: Set(Some(cell.user_name().to_owned())),
        decided_at: Set(Some(now)),
        expires_at: Set(expires_at),
        ..Default::default()
    };
    let log = decided.update(&transaction).await?;
    transaction.commit().await?;

    let (details, name) = if approves {
        let ends_at = iso_date(&log.expires_at);
        let details = format!(
            "Accès exceptionnel de {} validé jusqu'à {ends_at}",
            log.actor_name
        );
        (details, "alert_break_glass_approved")
    } else {
        let details = format!("Accès exceptionnel de {} refusé", log.actor_name);
        (details, "alert_break_glass_rejected")
    };
    cell.noted(&engine, "Sécurité", ACTION, &details).await;
    let (actor, until) = (alerts::mention(cell.user_id()), until(&log));
    let text = alerts::text_of(name, &[("actor", &actor), ("until", &until)]);
    cell.tell(db, alerts::BREAK_GLASS, text, vec![log.actor_id.clone()]);
    Ok(answer(&log))
}

/// `POST /wellbeing/break-glass/{log_id}/end`: who asked gives their access or their
/// request up; the cell and the owner take back anyone's.
pub async fn end(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LogInPath { log_id }): Path<LogInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;

    let transaction = db.begin().await?;
    let unknown = "api.wellbeing_emergency_not_found";
    let log = locked(&transaction, &cell, &log_id, unknown).await?;
    let is_own = log.actor_id == cell.user_id();
    if !is_own && !cell.is_in_team && !cell.is_owner {
        return Err(closed("api.wellbeing_emergency_enders_only"));
    }
    let now = now();
    if !matches!(log.status.as_str(), APPROVED | PENDING) || log.expires_at <= now {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.wellbeing_emergency_over",
        ));
    }
    let ended = ActiveModel {
        id: Set(log.id),
        status: Set("ENDED".to_owned()),
        ended_by_id: Set(Some(cell.user_id().to_owned())),
        ended_by_name: Set(Some(cell.user_name().to_owned())),
        ended_at: Set(Some(now)),
        expires_at: Set(now),
        ..Default::default()
    };
    let log = ended.update(&transaction).await?;
    transaction.commit().await?;

    let how = if is_own {
        "arrêté par son auteur"
    } else {
        "révoqué"
    };
    let details = format!("Accès exceptionnel de {} {how}", log.actor_name);
    cell.noted(&engine, "Sécurité", ACTION, &details).await;
    let actor = alerts::mention(cell.user_id());
    let text = alerts::text_of("alert_break_glass_ended", &[("actor", &actor)]);
    let told = if is_own {
        Vec::new()
    } else {
        vec![log.actor_id.clone()]
    };
    cell.tell(db, alerts::BREAK_GLASS, text, told);
    Ok(answer(&log))
}
