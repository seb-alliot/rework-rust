//! `POST /raid-protection/audit/fix` and `/audit/fix-all`: what the audit offers to put
//! right, done on Discord or in the settings of the bot.
//!
//! The audit is made again first: the only thing taken from who asks is which finding.
// Bot: securityAuditService.ts, `applyAuditFix`, `applySafeAuditFixes`.
mod changes;

use runique::{
    prelude::{serde_json::json, *},
    translation::{current_lang, t, with_lang},
};

use super::{
    audit,
    report::{Finding, Fix, Severity},
};
use crate::{Doing, enter};
use base_web::{request::JsonBody, response::Failure};
use changes::apply;
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// A fix made, or not, and what it says.
#[derive(Clone, Serialize)]
pub struct Fixed {
    pub id: String,
    pub title: String,
    pub message: String,
}

#[derive(Clone, Default, Serialize)]
pub struct Batch {
    pub applied: Vec<Fixed>,
    pub failed: Vec<Fixed>,
}

/// `{ findingId }`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let id = sent["findingId"].as_str().unwrap_or_default();
    let message = fix(&engine, &member, id).await?;
    let report = audit(&engine.db, &member.guild_id, false).await?.shown();
    let answer = json!({ "success": true, "message": message, "report": report });
    Ok(Json(answer).into_response())
}

pub async fn send_all(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let Batch { applied, failed } = fix_all(&engine, &member).await?;
    let report = audit(&engine.db, &member.guild_id, false).await?.shown();
    let answer = json!({
        "success": true,
        "applied": applied,
        "failed": failed,
        "report": report,
    });
    Ok(Json(answer).into_response())
}

/// Puts one finding right and says what was done.
pub async fn fix(engine: &AEngine, member: &InGuild, finding_id: &str) -> Result<String, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    if finding_id.is_empty() {
        return Err(refused(&t("api.audit_finding_missing")));
    }
    let audited = audit(&engine.db, &member.guild_id, false).await?;
    let found = audited.report.findings.iter();
    let found = found
        .filter(|finding| finding.id == finding_id)
        .find_map(|finding| Some((finding, finding.fix.as_ref()?)));
    let Some((_, fix)) = found else {
        return Err(refused(&audited.report.say("outcome_stale")));
    };
    let reason = format!("Correctif d'audit appliqué par {}", named(member));
    let message = apply(engine, &audited, fix, &reason)
        .await
        .map_err(|why| refused(&why))?;
    let action = format!("Correctif de sécurité appliqué : {finding_id}");
    note(engine, member, &action, &message).await;
    Ok(message)
}

/// Puts right all that takes nothing from anybody: a fix that changes permissions is
/// confirmed on its own.
pub async fn fix_all(engine: &AEngine, member: &InGuild) -> Result<Batch, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    // To the end, even when the page is closed meanwhile.
    let work = make_all(engine.clone(), member.clone());
    let done = tokio::spawn(with_lang(current_lang(), work)).await;
    done.unwrap_or_else(|error| {
        tracing::error!(%error, "correctifs d'audit interrompus");
        let why = t("api.raid_work_broken");
        Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
    })
}

async fn make_all(engine: AEngine, member: InGuild) -> Result<Batch, Failure> {
    let audited = audit(&engine.db, &member.guild_id, false).await?;
    let reason = format!("Correctifs d'audit appliques en lot par {}", named(&member));
    let mut batch = Batch::default();
    let is_safe = |fix: &&Fix| fix.risky != Some(true);
    let offered = audited.report.findings.iter();
    let offered = offered.filter(|finding| finding.severity != Severity::Ok);
    let offered: Vec<(&Finding, &Fix)> = offered
        .filter_map(|finding| Some((finding, finding.fix.as_ref().filter(is_safe)?)))
        .collect();
    // One after the other: several write the same row.
    for (finding, fix) in offered {
        let (message, list) = match apply(&engine, &audited, fix, &reason).await {
            Ok(message) => (message, &mut batch.applied),
            Err(why) => (why, &mut batch.failed),
        };
        list.push(Fixed {
            id: finding.id.to_string(),
            title: finding.title.clone(),
            message,
        });
    }
    if !batch.applied.is_empty() {
        let action = format!(
            "Correctifs de securite appliques en lot : {}",
            batch.applied.len()
        );
        let titles = batch.applied.iter().map(|fixed| fixed.title.as_str());
        let titles = titles.collect::<Vec<_>>().join(", ");
        note(&engine, &member, &action, &titles).await;
    }
    Ok(batch)
}

fn named(member: &InGuild) -> String {
    let session = &member.session;
    format!("{} ({})", session.username, session.user_id)
}

async fn note(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(&engine.db, member, "SecurityAudit", action, details).await;
}
