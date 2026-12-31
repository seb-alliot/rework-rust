//! An incident decided once, from the dashboard or by the buttons of its message, and all
//! that comes after.
// Bot: reportService.ts, `settleIncident`, `handleReportDecision`.
use runique::sea_orm::{TransactionTrait, UpdateMany};
use runique::{
    aliases::ADb,
    prelude::*,
    translation::{current_lang, with_lang},
};

use super::{preventive, reporters, staff_message};
use crate::settings;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_protection::{member_report as report, report_incident as incident};
use guild_core::{language, network::data_server_of};
use guild_moderation::applied_sanctions::Person;

const PENDING: &str = "PENDING";
const OPEN: &str = "OPEN";

/// The longest reason of a refusal.
pub const LONGEST_NOTE: u16 = 500;

/// What the staff of a server decides.
pub struct Decision<'a> {
    pub guild_id: &'a str,
    pub moderator: Person,
    pub is_accepted: bool,
    /// Why it is refused, as it was typed.
    pub note: Option<&'a str>,
}

/// An incident just decided.
pub(super) struct Settled {
    /// It is written under the server that holds the data of the network.
    pub(super) incident: incident::Model,
    pub(super) is_accepted: bool,
    pub(super) moderator: Person,
    /// The server the staff works on.
    pub(super) guild_id: String,
}

/// Decides a report, and with it all those about the same incident. `None` once it was
/// decided.
pub async fn settle_report(
    db: &ADb,
    report_id: &str,
    decision: Decision<'_>,
) -> Result<Option<report::Model>, DbErr> {
    let data_id = data_server_of(db, decision.guild_id, report::Entity).await;
    let found = search!(report::Entity =>
        Id eq report_id, GuildId eq data_id, Status eq PENDING)
    .first(db)
    .await?;
    let Some(found) = found else {
        return Ok(None);
    };
    let decided = match found.incident_id.as_deref() {
        Some(incident_id) => settle(db, incident_id, decision).await?.unwrap_or_default(),
        // Sent before the reports were grouped: it has neither message nor sanction.
        None => {
            close_reports(&decision.moderator.id, decision.is_accepted)
                .filter(report::Column::Id.eq(report_id))
                .exec_with_returning(db)
                .await?
        }
    };
    Ok(decided.into_iter().find(|decided| decided.id == report_id))
}

/// Decides an incident; gives the reports it closes. Of two decisions sent together, the
/// second gets `None` and changes nothing.
pub async fn settle(
    db: &ADb,
    incident_id: &str,
    decision: Decision<'_>,
) -> Result<Option<Vec<report::Model>>, DbErr> {
    let Decision {
        guild_id,
        moderator,
        is_accepted,
        note,
    } = decision;
    let data_id = data_server_of(db, guild_id, incident::Entity).await;
    let note = note.map(|note| cleaned(note, LONGEST_NOTE.into()));
    let changes = db.begin().await?;
    let claimed = incident::Entity::update_many()
        .set(incident::ActiveModel {
            status: Set(if is_accepted { "ACCEPTED" } else { "REFUSED" }.to_string()),
            handled_by_id: Set(Some(moderator.id.clone())),
            handled_at: Set(Some(now())),
            note: Set(note.filter(|note| !note.is_empty())),
            closed_by_sanction_id: Set(None),
            ..Default::default()
        })
        .filter(incident::Column::Id.eq(incident_id))
        .filter(incident::Column::GuildId.eq(data_id))
        .filter(incident::Column::Status.eq(OPEN))
        .exec_with_returning(&changes)
        .await?;
    let Some(incident) = claimed.into_iter().next() else {
        return Ok(None);
    };
    let closed = close_reports(&moderator.id, is_accepted)
        .filter(report::Column::IncidentId.eq(incident_id))
        .exec_with_returning(&changes)
        .await?;
    changes.commit().await?;

    let settled = Settled {
        incident,
        is_accepted,
        moderator,
        guild_id: guild_id.to_string(),
    };
    // To the end, even when the page is closed meanwhile: it is decided for good.
    let work = with_lang(current_lang(), follow(db.clone(), settled));
    if let Err(error) = tokio::spawn(work).await {
        tracing::error!(%error, incident_id, "suite d'un signalement interrompue");
    }
    Ok(Some(closed))
}

/// What somebody typed, on one line and cut to `longest`.
pub fn cleaned(typed: &str, longest: usize) -> String {
    let words: Vec<&str> = typed.split_whitespace().collect();
    cut_text(&words.join(" "), longest).to_string()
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
