//! `PATCH /absences/{absence_id}`: accepted, refused, called off or ended, and whoever is
//! away hears it.
// Bot: routes/dashboard/leadership/absences.ts and staffLeadershipService.ts,
// `updateAbsenceStatus`.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{ABSENCES, deletion::AbsenceInPath, note, told, transitions::publish};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_member as staff,
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    language,
    network::data_server,
    staff_rows::Absence,
};
use member_notifications::{
    kinds::{ABSENCE_DECIDED, Severity},
    sending::{Notice, Ways, send_or_log},
};

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

/// `{ status, note? }`. By who moderates or configures the section, and by the superior
/// chosen for an absence that waits for them.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AbsenceInPath { absence_id }): Path<AbsenceInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, ABSENCES).await?.rights(ABSENCES);
    let decides_all =
        member.access.can_manage_settings() || rights.can_moderate || rights.can_configure;
    let my_id = member.session.user_id.as_str();
    let data_id = data_server(db, &member.guild_id).await;

    let status = body.get("status").and_then(Value::as_str);
    let status = status.filter(|status| !status.is_empty());
    let answers_request = matches!(status, Some("APPROVED" | "REJECTED"));
    let not_yours = || refused(StatusCode::FORBIDDEN, "api.absence_decision_refused");
    if !decides_all && !answers_request {
        return Err(not_yours());
    }
    let wrong = |key: &str| refused(StatusCode::BAD_REQUEST, key);
    let status = status.ok_or_else(|| wrong("api.absence_status_missing"))?;
    let status: AbsenceStatus = status
        .parse()
        .ok()
        .filter(|status| *status != AbsenceStatus::Pending)
        .ok_or_else(|| wrong("api.absence_status_invalid"))?;

    // Read under a lock: of two decisions made together, the second sees the first.
    let transaction = db.begin().await?;
    let before = search!(absence::Entity => Id eq absence_id.as_str(), GuildId eq data_id.as_str())
        .into_select()
        .lock(sea_query::LockType::NoKeyUpdate)
        .one(&transaction)
        .await?;
    let is_mine = |absence: &absence::Model| {
        absence.status == AbsenceStatus::Pending
            && absence.superior_user_id.as_deref() == Some(my_id)
    };
    if !decides_all && !before.as_ref().is_some_and(is_mine) {
        return Err(not_yours());
    }
    let before = before.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.absence_not_found"))?;
    let is_over = matches!(status, AbsenceStatus::Ended | AbsenceStatus::Canceled);
    let decided = absence::ActiveModel {
        id: Set(before.id),
        decision_by_user_id: Set(Some(my_id.to_string())),
        decision_note: match body.get("note").and_then(Value::as_str) {
            Some(note) => Set(Some(note.to_string())),
            None => NotSet,
        },
        decided_at: Set(Some(now())),
        ended_by_user_id: Set(is_over.then(|| my_id.to_string())),
        ended_at: Set(is_over.then(now)),
        status: Set(status),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;

    let status = decided.status.db_value();
    let action = format!("Décision absence ({status})");
    let details = format!("Absence {absence_id} mise au statut {status}");
    note(db, &member, &action, &details).await;
    told(&engine, &member.guild_id).await;
    let away = search!(staff::Entity => Id eq decided.staff_user_id.as_str())
        .into_select()
        .select_only()
        .column(staff::Column::UserId)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if let Some(user_id) = away {
        publish(&decided, &user_id, Some(&before.status));
        if user_id != my_id {
            tell_away(db, &member, &decided, &user_id).await;
        }
    }
    Ok(Json(json!({ "absence": Absence::from(&decided) })).into_response())
}

async fn tell_away(db: &ADb, member: &InGuild, decided: &absence::Model, user_id: &str) {
    let lang = language::spoken_on(db, &member.guild_id).await;
    let title = lang.get("bot.y6_staff_notif_updated_title");
    let message = lang
        .get("bot.y6_staff_notif_updated")
        .replace("{status}", decided.status.db_value());
    let notice = Notice {
        guild_id: &member.guild_id,
        user_id,
        kind: &ABSENCE_DECIDED,
        title: &title,
        message: &message,
        severity: match decided.status {
            AbsenceStatus::Approved => Severity::Success,
            AbsenceStatus::Rejected => Severity::Error,
            _ => Severity::Info,
        },
        link: Some("/planning"),
        actor_id: Some(&member.session.user_id),
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}
