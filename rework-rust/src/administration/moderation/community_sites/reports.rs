//! The sites reported, and what is decided of them.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::refused;
use crate::{Decision, enter, log};
use base::{
    auth::signed_in::SignedIn,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_websites::{
    community_site as site, site_report as report, site_report::SiteReportStatus,
};

const MOST_REPORTS: u64 = 200;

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

#[derive(Serialize)]
pub struct ReportsAnswer<'a> {
    pub reports: Vec<ShownReport<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReport<'a> {
    pub id: &'a str,
    pub site_id: &'a str,
    pub guild_id: &'a str,
    pub path: &'a str,
    pub reason: &'a str,
    pub details: Option<&'a str>,
    pub status: &'a str,
    pub created_at: String,
    pub resolved_at: Option<String>,
    pub site: Option<ListedReport<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedReport<'a> {
    pub slug: &'a str,
    pub name: Option<&'a str>,
    pub suspended_at: Option<String>,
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

    let reports: Vec<_> = reports
        .iter()
        .map(|report| {
            let site = sites
                .get(&report.site_id)
                .map(|(slug, name, suspended_at)| ListedReport {
                    slug,
                    name: name.as_deref(),
                    suspended_at: suspended_at.as_ref().map(iso_date),
                });
            ShownReport {
                id: &report.id,
                site_id: &report.site_id,
                guild_id: &report.guild_id,
                path: &report.path,
                reason: &report.reason,
                details: report.details.as_deref(),
                status: report.status.db_value(),
                created_at: iso_date(&report.created_at),
                resolved_at: report.resolved_at.as_ref().map(iso_date),
                site,
            }
        })
        .collect();
    Ok(Json(ReportsAnswer { reports }).into_response())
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
        target_type: Some("site"),
        target_id: Some(&found.site_id),
        summary: format!("Signalement {} → {wanted}", found.id),
        metadata: None,
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}
