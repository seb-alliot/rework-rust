//! `PATCH /absences/{absence_id}`: accepted, refused, called off or ended, and whoever is
//! away hears it.
// Bot: routes/dashboard/leadership/absences.ts and staffLeadershipService.ts,
// `updateAbsenceStatus`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
};

use super::{ABSENCES, deletion::AbsenceInPath, note, told, transitions::publish};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_member as staff,
};
use guild_core::{
    access::Own, features::sections::Sections, language, network::data_server, staff_rows::Absence,
};
use member_notifications::{
    kinds::{ABSENCE_DECIDED, Severity},
    sending::{Notice, Ways, send_or_log},
};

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

    let status = body.get("status").and_then(Value::as_str);
    let status = status.filter(|status| !status.is_empty());
    let answers_request = matches!(status, Some("APPROVED" | "REJECTED"));
    let not_yours = || Failure::because(StatusCode::FORBIDDEN, "api.absence_decision_refused");
    if !decides_all && !answers_request {
        return Err(not_yours());
    }
    let wrong = |key: &str| Failure::wrong(key);
    let status = status.ok_or_else(|| wrong("api.absence_status_missing"))?;
    let status: AbsenceStatus = status
        .parse()
        .ok()
        .filter(|status| *status != AbsenceStatus::Pending)
        .ok_or_else(|| wrong("api.absence_status_invalid"))?;

    let is_mine = |absence: &absence::Model| {
        absence.status == AbsenceStatus::Pending
            && absence.superior_user_id.as_deref() == Some(my_id)
    };
    let decision = Decision {
        status,
        by: my_id,
        note: body.get("note").and_then(Value::as_str),
    };
    let may = |absence: &absence::Model| decides_all || is_mine(absence);
    let guild_id = member.guild_id.as_str();
    let (decided, away) = match change(&engine, guild_id, &absence_id, &decision, may).await? {
        Changed::Now(decided, away) => (decided, away),
        Changed::Refused => return Err(not_yours()),
        Changed::Unknown if !decides_all => return Err(not_yours()),
        Changed::Unknown => return Err(Failure::unknown("api.absence_not_found")),
    };

    let status = decided.status.db_value();
    let action = format!("Décision absence ({status})");
    let details = format!("Absence {absence_id} mise au statut {status}");
    note(db, &member, &action, &details).await;
    tell_away(db, guild_id, &decided, away.as_deref(), my_id).await;
    Ok(Json(json!({ "absence": Absence::from(&*decided) })).into_response())
}

pub struct Decision<'a> {
    pub status: AbsenceStatus,
    pub by: &'a str,
    /// Without one, the last note stays.
    pub note: Option<&'a str>,
}

/// What became of a decision.
pub enum Changed {
    /// With whoever is away.
    Now(Box<absence::Model>, Option<String>),
    /// The absence isn't theirs to decide, or not any more.
    Refused,
    Unknown,
}

/// Writes the decision, when `may` agrees to it once the absence is read. Whoever is away
/// is told by [`tell_away`].
pub async fn change(
    engine: &AEngine,
    guild_id: &str,
    absence_id: &str,
    decision: &Decision<'_>,
    may: impl Fn(&absence::Model) -> bool,
) -> Result<Changed, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    // Read under a lock: of two decisions made together, the second sees the first.
    let transaction = db.begin().await?;
    let before = search!(absence::Entity => Id eq absence_id, GuildId eq data_id.as_str())
        .into_select()
        .lock(sea_query::LockType::NoKeyUpdate)
        .one(&transaction)
        .await?;
    let before = match before {
        Some(before) if may(&before) => before,
        Some(_) => return Ok(Changed::Refused),
        None => return Ok(Changed::Unknown),
    };
    let is_over = matches!(
        decision.status,
        AbsenceStatus::Ended | AbsenceStatus::Canceled
    );
    let decided = absence::ActiveModel {
        id: Set(before.id),
        decision_by_user_id: Set(Some(decision.by.to_string())),
        decision_note: match decision.note {
            Some(note) => Set(Some(note.to_string())),
            None => NotSet,
        },
        decided_at: Set(Some(now())),
        ended_by_user_id: Set(is_over.then(|| decision.by.to_string())),
        ended_at: Set(is_over.then(now)),
        status: Set(decision.status.clone()),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;

    told(engine, guild_id).await;
    let away = search!(staff::Entity => Id eq decided.staff_user_id.as_str())
        .into_select()
        .select_only()
        .column(staff::Column::UserId)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if let Some(user_id) = &away {
        publish(&decided, user_id, Some(&before.status));
    }
    Ok(Changed::Now(Box::new(decided), away))
}

/// Tells whoever is away what was decided, unless they did it themselves.
pub async fn tell_away(
    db: &ADb,
    guild_id: &str,
    decided: &absence::Model,
    away: Option<&str>,
    decided_by: &str,
) {
    let Some(user_id) = away.filter(|away| *away != decided_by) else {
        return;
    };
    let lang = language::spoken_on(db, guild_id).await;
    let title = lang.get("bot.y6_staff_notif_updated_title");
    let message = lang
        .get("bot.y6_staff_notif_updated")
        .replace("{status}", decided.status.db_value());
    let notice = Notice {
        guild_id,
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
        actor_id: Some(decided_by),
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}
