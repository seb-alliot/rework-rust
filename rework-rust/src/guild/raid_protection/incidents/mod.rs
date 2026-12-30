//! `POST /raid-protection/reports/{report_id}/decision`: the staff accepts a report or
//! refuses it, and with it all those about the same incident. Its message is then closed,
//! who reported is told, and a silence given meanwhile is confirmed or lifted.
// Bot: reportService.ts, `handleReportDecision`, `settleIncident`.
mod preventive;
mod reporters;
mod staff_message;

use runique::sea_orm::{TransactionTrait, UpdateMany};
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::{current_lang, t, with_lang},
};

use crate::{Doing, answer_of, enter, reports::report_as_json, settings};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_protection::{member_report as report, report_incident as incident};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server_of,
};
use guild_moderation::applied_sanctions::Person;

const PENDING: &str = "PENDING";
const OPEN: &str = "OPEN";

#[derive(Deserialize)]
pub struct ReportInPath {
    report_id: String,
}

/// An incident just decided.
struct Settled {
    incident: incident::Model,
    is_accepted: bool,
    moderator: Person,
    /// The server the staff works on, and the one that holds its data.
    guild_id: String,
    data_id: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ReportInPath { report_id }): Path<ReportInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_accepted = sent.get("resolved").and_then(Value::as_bool) == Some(true);
    let decided = decide(&engine, &member, &report_id, is_accepted).await?;
    Ok(answer_of("report", report_as_json(&decided)))
}

/// Decides a report once: of two decisions sent together, the second is refused.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    report_id: &str,
    is_accepted: bool,
) -> Result<report::Model, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let data_id = data_server_of(db, &member.guild_id, report::Entity).await;
    let handled = || {
        let why = t("api.raid_report_handled");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    };
    let found = search!(report::Entity =>
        Id eq report_id, GuildId eq data_id.as_str(), Status eq PENDING)
    .first(db)
    .await?
    .ok_or_else(handled)?;
    let moderator = Person::from(member);

    let Some(incident_id) = found.incident_id.as_deref() else {
        // Sent before the reports were grouped: it has neither message nor sanction.
        let decided = close_reports(&moderator.id, is_accepted)
            .filter(report::Column::Id.eq(report_id))
            .exec_with_returning(db)
            .await?;
        return decided.into_iter().next().ok_or_else(handled);
    };

    let changes = db.begin().await?;
    let claimed = incident::Entity::update_many()
        .set(incident::ActiveModel {
            status: Set(if is_accepted { "ACCEPTED" } else { "REFUSED" }.to_string()),
            handled_by_id: Set(Some(moderator.id.clone())),
            handled_at: Set(Some(now())),
            note: Set(None),
            closed_by_sanction_id: Set(None),
            ..Default::default()
        })
        .filter(incident::Column::Id.eq(incident_id))
        .filter(incident::Column::GuildId.eq(data_id.as_str()))
        .filter(incident::Column::Status.eq(OPEN))
        .exec_with_returning(&changes)
        .await?;
    let incident = claimed.into_iter().next().ok_or_else(handled)?;
    let closed = close_reports(&moderator.id, is_accepted)
        .filter(report::Column::IncidentId.eq(incident_id))
        .exec_with_returning(&changes)
        .await?;
    changes.commit().await?;

    let settled = Settled {
        incident,
        is_accepted,
        moderator,
        guild_id: member.guild_id.clone(),
        data_id,
    };
    // To the end, even when the page is closed meanwhile: it is decided for good.
    let work = with_lang(current_lang(), follow(db.clone(), settled));
    if let Err(error) = tokio::spawn(work).await {
        tracing::error!(%error, report_id, "suite d'un signalement interrompue");
    }
    let decided = closed.into_iter().find(|closed| closed.id == report_id);
    decided.ok_or_else(handled)
}

/// Gives the pending reports their answer; the caller says which.
fn close_reports(moderator_id: &str, is_accepted: bool) -> UpdateMany<report::Entity> {
    let status = if is_accepted { "RESOLVED" } else { "DISMISSED" };
    report::Entity::update_many()
        .set(report::ActiveModel {
            status: Set(status.to_string()),
            handled_by_id: Set(Some(moderator_id.to_string())),
            handled_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(report::Column::Status.eq(PENDING))
}

/// All that comes after the decision. Nothing there undoes it: what fails is logged.
async fn follow(db: ADb, settled: Settled) {
    let log = |error: Failure, what: &str| {
        let id = &settled.incident.id;
        tracing::warn!(?error, id, what, "suite d'un signalement en échec");
    };
    let lang = language::spoken_on(&db, &settled.guild_id).await;
    let settings = match settings::of_server(&db, &settled.guild_id).await {
        Ok(settings) => settings,
        Err(error) => return log(error.into(), "réglages"),
    };
    if let Err(error) = preventive::settle(&db, &settled, lang).await {
        log(error, "silence préventif");
    }
    let is_anonymous = settings.reports_anonymous;
    if let Err(error) = staff_message::close(&db, &settled, is_anonymous, lang).await {
        log(error, "message du staff");
    }
    if let Err(error) = reporters::answer(&db, &settled, &settings, lang).await {
        log(error, "signalants");
    }
}
