//! Asking to leave the staff, and what the administrators decide of it.
use runique::sea_orm::TransactionTrait;
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::resignations::ListedResignation;
use crate::{enter, record_write, refused};
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_team::{
    staff_member,
    staff_resignation::{ActiveModel, Column, Entity, Model, ResignationStatus},
};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server_of,
};
use member_notifications::{
    kinds::{RESIGNATION_DECIDED, RESIGNATION_REQUESTED, Severity},
    sending::{Notice, Ways, send_or_log, send_to_each},
};

const LONGEST_REASON: usize = 500;
/// The grades that hear about a request.
const IN_CHARGE: [&str; 5] = [
    "Manager",
    "Admin",
    "Administrateur",
    "Fondateur",
    "Direction",
];

#[derive(Deserialize)]
pub struct ResignationInPath {
    pub resignation_id: String,
}

/// `POST /staff/resignations`: `{ reason }`. Any member of the staff asks for
/// themselves, one request at a time.
pub async fn ask(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let reason = cut_text(text(sent.get("reason")), LONGEST_REASON);
    if reason.is_empty() {
        let why = "api.resignation_reason_missing";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let user_id = member.session.user_id.as_str();

    let transaction = db.begin().await?;
    // Their line is held, so that two requests at once don't both pass the check.
    let asking = search!(staff_member::Entity =>
        GuildId eq data_id.as_str(), UserId eq user_id, asc CreatedAt)
    .into_select()
    .lock(sea_query::LockType::NoKeyUpdate)
    .one(&transaction)
    .await?;
    let Some(asking) = asking else {
        let why = "api.resignation_not_in_staff";
        return Err(refused(StatusCode::FORBIDDEN, why));
    };
    let waiting = search!(Entity =>
        GuildId eq data_id.as_str(), StaffUserId eq asking.id.as_str(),
        Status eq ResignationStatus::Pending)
    .into_select()
    .one(&transaction)
    .await?;
    if let Some(waiting) = waiting {
        let why = json!({
            "error": t("api.resignation_already_asked"),
            "resignation": ListedResignation::from(&waiting),
        });
        return Err(Failure::Refused(StatusCode::CONFLICT, why));
    }
    let asked = ActiveModel {
        guild_id: Set(data_id.clone()),
        staff_user_id: Set(asking.id.clone()),
        reason: Set(reason.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;

    if let Err(error) = tell_those_in_charge(&engine, &member, &asking, &asked).await {
        tracing::warn!(%error, "demande de démission non annoncée");
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({ "resignation": ListedResignation::from(&asked) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn tell_those_in_charge(
    engine: &AEngine,
    member: &InGuild,
    asking: &staff_member::Model,
    asked: &Model,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let in_charge: Vec<String> = search!(staff_member::Entity =>
        GuildId eq asked.guild_id.as_str(), Grade in (IN_CHARGE))
    .into_select()
    .select_only()
    .column(staff_member::Column::UserId)
    .into_tuple()
    .all(db)
    .await?;
    if in_charge.is_empty() {
        return Ok(());
    }
    let lang = language::spoken_on(db, &member.guild_id).await;
    let name = asking.username.as_deref().unwrap_or(&asking.user_id);
    let title = lang.get("api.resignation_asked_title");
    let message = lang
        .get("api.resignation_asked")
        .replace("{name}", name)
        .replace("{reason}", &asked.reason);
    let notice = Notice {
        guild_id: &member.guild_id,
        user_id: "",
        kind: &RESIGNATION_REQUESTED,
        title: &title,
        message: &message,
        severity: Severity::Warning,
        link: Some("/staff-management?tab=resignations"),
        actor_id: Some(&asking.user_id),
        data: Some(json!({ "resignationId": asked.id })),
    };
    let in_charge = in_charge.iter().map(String::as_str);
    send_to_each(db, in_charge, &notice, Ways::default).await;
    Ok(())
}

/// The request of the server and who made it; `None` when it isn't there.
pub(super) async fn asked_on(
    db: &ADb,
    data_id: &str,
    id: &str,
) -> Result<Option<(Model, staff_member::Model)>, DbErr> {
    let found = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .find_also_related(staff_member::Entity)
        .one(db)
        .await?;
    Ok(found.and_then(|(asked, asking)| Some((asked, asking?))))
}

/// `PATCH /staff/resignations/{resignation_id}`: `{ action, note? }`, `APPROVED` or
/// `REJECTED`. For administrators.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ResignationInPath { resignation_id }): Path<ResignationInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let action = text(sent.get("action"));
    let decision = match action {
        "APPROVED" => ResignationStatus::Approved,
        "REJECTED" => ResignationStatus::Rejected,
        _ => {
            let why = "api.resignation_action_invalid";
            return Err(refused(StatusCode::BAD_REQUEST, why));
        }
    };
    let is_approved = decision == ResignationStatus::Approved;
    let note = sent.get("note").and_then(|note| note.as_str());
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let found = asked_on(db, &data_id, &resignation_id).await?;
    let Some((_, asking)) = found else {
        let why = "api.resignation_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };

    // Only a request still waiting is decided, once.
    let decided = Entity::update_many()
        .set(ActiveModel {
            status: Set(decision),
            decision_by_user_id: Set(Some(member.session.user_id.clone())),
            decision_note: Set(note.map(str::to_string)),
            decided_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(resignation_id.as_str()))
        .filter(Column::Status.eq(ResignationStatus::Pending))
        .exec_with_returning(db)
        .await?;
    let Some(decided) = decided.first() else {
        let why = "api.resignation_already_decided";
        return Err(refused(StatusCode::CONFLICT, why));
    };

    let note = note.filter(|note| !note.is_empty());
    tell_decision(&engine, &member, &asking.user_id, is_approved, note).await;
    let said = if is_approved {
        "approuvée"
    } else {
        "refusée"
    };
    let name = asking.username.as_deref().unwrap_or(&asking.user_id);
    let why = note.map(|note| format!(" ({note})")).unwrap_or_default();
    let details = format!("Résignation {resignation_id} de {name} → {action}{why}");
    record_write(&engine, &member, &format!("Démission {said}"), &details).await;
    let answer = json!({ "resignation": ListedResignation::from(decided) });
    Ok(Json(answer).into_response())
}

async fn tell_decision(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
    is_approved: bool,
    note: Option<&str>,
) {
    let db = &engine.db;
    let lang = language::spoken_on(db, &member.guild_id).await;
    let (key, severity) = if is_approved {
        ("api.resignation_approved", Severity::Success)
    } else {
        ("api.resignation_rejected", Severity::Error)
    };
    let title = lang.get(&format!("{key}_title"));
    let mut message = lang.get(key).into_owned();
    if let Some(note) = note {
        let note = lang.get(&format!("{key}_note")).replace("{note}", note);
        message = format!("{message}\n\n{note}");
    }
    let notice = Notice {
        guild_id: &member.guild_id,
        user_id,
        kind: &RESIGNATION_DECIDED,
        title: &title,
        message: &message,
        severity,
        link: Some("/profile"),
        actor_id: Some(&member.session.user_id),
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}
