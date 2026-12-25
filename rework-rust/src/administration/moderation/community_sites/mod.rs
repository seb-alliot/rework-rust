//! `/api/admin/sites`: the community sites members reported and the
//! templates of the gallery that were reported or hidden.
//!
//! "Report this site" reaches Kotbo's administrators, not the managers of
//! the server. A suspended site is offline, and can't be published again until
//! it is allowed back. Listing the sites names their servers from Discord: that
//! stays with the bot.
mod reports;
mod shared_templates;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::TransactionTrait;

use base_auth::signed_in::SignedIn;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use bot_administrators::{Decision, enter, log};
use entities_websites::{
    community_site as site, site_report as report, site_report::SiteReportStatus,
};
use guild_community_site::is_row_id;

pub use reports::{decide_report, read_reports};
pub use shared_templates::{hide_template, read_reported_templates};

const LONGEST_REASON: usize = 500;

/// What the journal shows of a reason; all of it is kept beside.
const LONGEST_REASON_SHOWN: usize = 200;

/// The page reads these refusals by their code.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::Refused(status, json!({ "error": code }))
}

#[derive(Deserialize)]
pub struct SiteInPath {
    site_id: String,
}

/// The refusal of a site that doesn't exist, when that is what `error` says.
fn unless_missing(error: DbErr) -> Failure {
    match error {
        DbErr::RecordNotUpdated => refused(StatusCode::NOT_FOUND, "site_missing"),
        error => error.into(),
    }
}

/// `POST /api/admin/sites/{site_id}/suspend`: takes a site offline, which
/// settles the reports still open about it.
pub async fn suspend(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(SiteInPath { site_id }): Path<SiteInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let reason = body.get("reason").and_then(Value::as_str);
    let reason = reason.unwrap_or_default().trim();
    if !is_row_id(&site_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_field"));
    }
    if reason.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "reason_required"));
    }

    let suspended_at = now();
    let transaction = db.begin().await?;
    let site = site::ActiveModel {
        id: Set(site_id.clone()),
        suspended_at: Set(Some(suspended_at)),
        suspended_by_id: Set(Some(session.user_id.clone())),
        suspended_reason: Set(Some(cut_text(reason, LONGEST_REASON).to_string())),
        published: Set(false),
        ..<site::ActiveModel as Default>::default()
    }
    .update(&transaction)
    .await
    .map_err(unless_missing)?;
    let settled = report::ActiveModel {
        status: Set(SiteReportStatus::Resolved),
        resolved_by_id: Set(Some(session.user_id.clone())),
        resolved_at: Set(Some(suspended_at)),
        ..<report::ActiveModel as Default>::default()
    };
    report::Entity::update_many()
        .set(settled)
        .filter(report::Column::SiteId.eq(site_id.as_str()))
        .filter(report::Column::Status.eq(SiteReportStatus::Open))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &site.guild_id).await;

    let shown = cut_text(reason, LONGEST_REASON_SHOWN);
    let decision = Decision {
        action: "site.suspend",
        target_type: Some("guild"),
        target_id: Some(&site.guild_id),
        summary: format!("Site /s/{} suspendu : {shown}", site.slug),
        metadata: Some(json!({ "siteId": site_id, "reason": reason })),
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /api/admin/sites/{site_id}/unsuspend`: its server may publish the
/// site again; it stays offline until then.
pub async fn unsuspend(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(SiteInPath { site_id }): Path<SiteInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    if !is_row_id(&site_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_field"));
    }

    let site = site::ActiveModel {
        id: Set(site_id.clone()),
        suspended_at: Set(None),
        suspended_by_id: Set(None),
        suspended_reason: Set(None),
        ..<site::ActiveModel as Default>::default()
    }
    .update(db)
    .await
    .map_err(unless_missing)?;
    forget_server_at_once(&engine, &site.guild_id).await;

    let decision = Decision {
        action: "site.unsuspend",
        target_type: Some("guild"),
        target_id: Some(&site.guild_id),
        summary: format!("Suspension du site /s/{} levée", site.slug),
        metadata: Some(json!({ "siteId": site_id })),
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}
