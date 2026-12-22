//! `/api/admin/sites`: the community sites members reported and the
//! templates of the gallery that were reported or hidden.
//!
//! "Report this site" reaches Kotbo's administrators, not the managers of
//! the server. Listing the sites names their servers from Discord, and
//! suspending one empties what the bot keeps of it: both stay with the bot.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use serde_json::{Value, json};

use super::{Decision, enter, log};
use crate::{
    auth::signed_in::SignedIn,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure},
    entities::{
        community_site as site,
        site_report::{self as report, SiteReportStatus},
        site_template as template,
    },
};

const MOST_REPORTS: u64 = 200;
const MOST_TEMPLATES: u64 = 100;

/// The page reads these refusals by their code.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::Refused(status, json!({ "error": code }))
}

fn status_named(name: &str) -> Option<SiteReportStatus> {
    match name {
        "OPEN" => Some(SiteReportStatus::Open),
        "RESOLVED" => Some(SiteReportStatus::Resolved),
        "DISMISSED" => Some(SiteReportStatus::Dismissed),
        _ => None,
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// `ALL`, or one status; the open reports without it.
    status: Option<String>,
}

/// `GET /api/admin/sites/reports?status=`: the latest first, each with the
/// site it is about.
pub async fn read_reports(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let mut reports = report::Entity::find()
        .order_by_desc(report::Column::CreatedAt)
        .limit(MOST_REPORTS);
    match asked.status.as_deref() {
        Some("ALL" | "") => {}
        None => reports = reports.filter(report::Column::Status.eq(SiteReportStatus::Open)),
        Some(name) => {
            let Some(status) = status_named(name) else {
                return Err(refused(StatusCode::BAD_REQUEST, "invalid_field"));
            };
            reports = reports.filter(report::Column::Status.eq(status));
        }
    }
    let reports = reports.all(db).await?;
    let sites = sites_of(db, &reports).await?;

    let reports: Vec<Value> = reports
        .iter()
        .map(|report| {
            let site = sites
                .get(&report.site_id)
                .map(|(slug, name, suspended_at)| {
                    json!({
                        "slug": slug,
                        "name": name,
                        "suspendedAt": suspended_at.as_ref().map(iso_date),
                    })
                });
            json!({
                "id": report.id,
                "siteId": report.site_id,
                "guildId": report.guild_id,
                "path": report.path,
                "reason": report.reason,
                "details": report.details,
                "status": report.status.db_value(),
                "createdAt": iso_date(&report.created_at),
                "resolvedAt": report.resolved_at.as_ref().map(iso_date),
                "site": site,
            })
        })
        .collect();
    Ok(Json(json!({ "reports": reports })).into_response())
}

/// What a report shows of its site: its address, its name, and since when it
/// is suspended.
type SiteCard = (String, Option<String>, Option<NaiveDateTime>);

async fn sites_of(db: &ADb, reports: &[report::Model]) -> Result<HashMap<String, SiteCard>, DbErr> {
    let ids: HashSet<&str> = reports
        .iter()
        .map(|report| report.site_id.as_str())
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let sites = site::Entity::find()
        .select_only()
        .columns([
            site::Column::Id,
            site::Column::Slug,
            site::Column::Name,
            site::Column::SuspendedAt,
        ])
        .filter(site::Column::Id.is_in(ids))
        .into_tuple::<(String, String, Option<String>, Option<NaiveDateTime>)>()
        .all(db)
        .await?;
    Ok(sites
        .into_iter()
        .map(|(id, slug, name, suspended_at)| (id, (slug, name, suspended_at)))
        .collect())
}

#[derive(Deserialize)]
pub struct ReportInPath {
    report_id: String,
}

/// `PATCH /api/admin/sites/reports/{report_id}`: settles a report, or opens
/// it again.
pub async fn decide_report(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(ReportInPath { report_id }): Path<ReportInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let wanted = body
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(status) = status_named(wanted) else {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_field"));
    };
    let Some(found) = report::Entity::find_by_id(report_id.as_str())
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "report_missing"));
    };

    let is_settled = status != SiteReportStatus::Open;
    report::ActiveModel {
        id: Set(found.id.clone()),
        status: Set(status),
        resolved_by_id: Set(is_settled.then(|| session.user_id.clone())),
        resolved_at: Set(is_settled.then(now)),
        ..Default::default()
    }
    .update(db)
    .await?;

    let decision = Decision {
        action: "site.report_status",
        target_type: "site",
        target_id: &found.site_id,
        summary: format!("Signalement {} → {wanted}", found.id),
        metadata: None,
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `GET /api/admin/sites/templates`: the templates hidden from the gallery
/// and those someone reported, the latest changed first.
pub async fn read_reported_templates(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let nobody: Vec<String> = Vec::new();
    let hidden_or_reported = Condition::any()
        .add(template::Column::Hidden.eq(true))
        .add(template::Column::ReporterIds.ne(nobody));
    let templates = template::Entity::find()
        .filter(hidden_or_reported)
        .order_by_desc(template::Column::UpdatedAt)
        .limit(MOST_TEMPLATES)
        .all(db)
        .await?;
    let templates: Vec<Value> = templates
        .iter()
        .map(|template| {
            json!({
                "id": template.id,
                "name": template.name,
                "authorGuildId": template.author_guild_id,
                "hidden": template.hidden,
                "reporterIds": template.reporter_ids.as_deref().unwrap_or_default(),
                "uses": template.uses,
                "createdAt": iso_date(&template.created_at),
            })
        })
        .collect();
    Ok(Json(json!({ "templates": templates })).into_response())
}

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// `POST /api/admin/sites/templates/{template_id}/hidden`: hides a template
/// from the gallery, or puts it back. Back in the gallery, its reports are
/// cleared: they were answered.
pub async fn hide_template(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let hidden = body.get("hidden").and_then(Value::as_bool) == Some(true);
    let is_known = template::Entity::find_by_id(template_id.as_str())
        .count(db)
        .await?
        > 0;
    if !is_known {
        return Err(refused(StatusCode::NOT_FOUND, "template_missing"));
    }

    let mut changes = template::ActiveModel {
        id: Set(template_id.clone()),
        hidden: Set(hidden),
        ..Default::default()
    };
    if !hidden {
        changes.reporter_ids = Set(Some(Vec::new()));
    }
    changes.update(db).await?;

    let (action, summary) = if hidden {
        ("site.template_hide", "Modèle de site masqué de la galerie")
    } else {
        (
            "site.template_show",
            "Modèle de site rétabli dans la galerie",
        )
    };
    let decision = Decision {
        action,
        target_type: "site_template",
        target_id: &template_id,
        summary: summary.to_string(),
        metadata: Some(json!({ "templateId": template_id })),
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}
