//! The report of a sanction, written by who gave it, then announced on the staff's
//! server.
// Bot: modules/sanctions.ts, `POST /sanctions/reports`; sanctionService.ts,
// `announceSanctionReportToStaff`.
use runique::sea_orm::{PaginatorTrait, TransactionTrait};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::report_changes::copy_to_linked_accounts;
use crate::{applied_sanctions::duration_label, bot_texts::said};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{requests::messages::Embed, server_content::server};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::{
    sanction,
    sanction_report::{ActiveModel, Entity, Model, SanctionType},
};
use guild_core::{
    access::InGuild,
    hold_server, journal, language,
    network::data_server,
    staff_server::{Alert, tell},
};

/// The proofs shown on the staff's server.
const MOST_PROOFS: usize = 5;
const LONGEST_VALUE: usize = 1024;
const RED: u32 = 0xed_4245;

/// What the staff writes in it; what is left empty comes from the sanction.
pub struct Written {
    pub incident_at: Option<NaiveDateTime>,
    pub duration_label: String,
    /// The articles, as JSON.
    pub broken_rules: String,
    pub detailed_reason: String,
    pub evidence_links: Vec<String>,
    pub additional_notes: Option<String>,
}

/// Writes the report of the sanction `sanction_id`, and those of its copies on the
/// linked accounts; gives its identifier. Whoever calls it has gone through
/// [`super::report_changes::check`].
pub async fn write(
    engine: &AEngine,
    member: &InGuild,
    sanction_id: &str,
    written: Written,
) -> Result<String, Failure> {
    let db = &engine.db;
    let (guild_id, session) = (member.guild_id.as_str(), &member.session);
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let wrong = |why: &str| refused(StatusCode::BAD_REQUEST, why);
    if sanction_id.is_empty() {
        return Err(wrong("api.sanction_report_without_sanction"));
    }
    let incident_at = written
        .incident_at
        .ok_or_else(|| wrong("api.sanction_report_date_invalid"))?;
    if written.evidence_links.is_empty() {
        return Err(wrong("api.sanction_report_without_proof"));
    }

    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    // The server is held meanwhile: sent twice at once, it is written once.
    hold_server(&transaction, data_id.as_str()).await?;
    let given = search!(sanction::Entity => Id eq sanction_id, GuildId eq data_id.as_str())
        .into_select()
        .one(&transaction)
        .await?
        .ok_or_else(|| {
            refused(
                StatusCode::NOT_FOUND,
                "api.sanction_report_sanction_unknown",
            )
        })?;
    if given.moderator_user_id != session.user_id {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.sanction_report_moderator_only",
        ));
    }
    let already = search!(Entity => GuildId eq data_id.as_str(), SanctionId eq sanction_id)
        .into_select()
        .count(&transaction)
        .await?;
    if already > 0 {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.sanction_report_already_written",
        ));
    }

    let or_given = |text: String| {
        if text.is_empty() {
            given.reason.clone()
        } else {
            text
        }
    };
    let broken_rules = or_given(written.broken_rules);
    let detailed_reason = or_given(written.detailed_reason);
    if broken_rules.is_empty() || detailed_reason.is_empty() {
        return Err(wrong("api.sanction_report_incomplete"));
    }
    let named = |tag: Option<&str>| {
        let tag = tag.map(str::trim).filter(|tag| !tag.is_empty());
        tag.map(str::to_string)
    };
    let Ok(kind) = given.kind.db_value().parse::<SanctionType>() else {
        return Err(wrong("api.payload_invalid"));
    };
    let label = Some(written.duration_label).filter(|label| !label.is_empty());
    let report = ActiveModel {
        guild_id: Set(data_id.clone()),
        sanction_id: Set(Some(given.id.clone())),
        staff_pseudo: Set(named(given.moderator_tag.as_deref())
            .or_else(|| named(Some(&session.username)))
            .unwrap_or_else(|| session.user_id.clone())),
        incident_at: Set(incident_at),
        member_pseudo: Set(named(given.target_tag.as_deref())
            .unwrap_or_else(|| format!("Utilisateur {}", given.target_user_id))),
        member_reference: Set(given.target_user_id.clone()),
        sanction_type: Set(kind),
        sanction_duration_label: Set(
            label.or_else(|| given.duration_seconds.and_then(duration_label))
        ),
        broken_rules: Set(broken_rules),
        detailed_reason: Set(detailed_reason),
        evidence_links: Set(Some(written.evidence_links)),
        additional_notes: Set(written.additional_notes),
        created_by_user_id: Set(session.user_id.clone()),
        created_by_tag: Set(named(Some(&session.username))),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;

    if let Err(error) = copy_to_linked_accounts(db, &data_id, &report).await {
        tracing::error!(%error, report = report.id, "rapport non recopié sur les comptes liés");
    }
    announce(db, guild_id, &report).await;
    let details = format!(
        "Rapport {} créé pour {} ({}).",
        report.id,
        report.member_pseudo,
        report.sanction_type.db_value(),
    );
    journal::note_by_hand(
        db,
        member,
        "Sanctions",
        "Création rapport sanction",
        &details,
    )
    .await;
    forget_server_at_once(engine, guild_id).await;
    Ok(report.id)
}

/// Tells the staff's server, when one is linked and has a channel for the reports.
async fn announce(db: &ADb, guild_id: &str, report: &Model) {
    let lang = language::spoken_on(db, guild_id).await;
    let known = server::server(guild_id).await.ok();
    let name = known.as_deref().and_then(Option::as_ref);
    let name = name.map_or(guild_id, |server| server.name.as_str());
    let text = |key: &str| said(lang, &format!("y5_sanctionService_{key}"), &[]);
    let shown = |text: &str| match cut_text(text, LONGEST_VALUE) {
        "" => "-".to_string(),
        text => text.to_string(),
    };
    let kind = report.sanction_type.db_value();
    let kind = match report.sanction_duration_label.as_deref() {
        Some(label) => format!("{kind} ({label})"),
        None => kind.to_string(),
    };
    let member = format!("{} ({})", report.member_pseudo, report.member_reference);
    let incident = format!("<t:{}:f>", report.incident_at.and_utc().timestamp());
    let mut fields = vec![
        (text("report_staff"), report.staff_pseudo.clone(), true),
        (text("report_member"), member, true),
        (text("field_type"), kind, true),
        (text("report_incident"), incident, true),
        (text("report_rules"), shown(&report.broken_rules), false),
        (text("report_detail"), shown(&report.detailed_reason), false),
    ];
    let links = report.evidence_links.iter().flatten().take(MOST_PROOFS);
    let links: Vec<String> = links
        .enumerate()
        .map(|(place, url)| {
            let number = (place + 1).to_string();
            let values = [("n", number.as_str()), ("url", url.as_str())];
            said(lang, "y5_sanctionService_report_evidence_link", &values)
        })
        .collect();
    if !links.is_empty() {
        fields.push((text("report_evidence"), links.join(" · "), false));
    }
    let values = [("server", name), ("id", report.id.as_str())];
    let embed = Embed {
        title: text("report_title"),
        color: RED,
        fields,
        footer: Some(said(lang, "y5_sanctionService_report_footer", &values)),
        ..Embed::default()
    };
    tell(db, guild_id, Alert::SanctionReport, embed).await;
}
