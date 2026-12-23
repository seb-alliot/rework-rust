//! `/admin/sites`: the sites of the communities, what was reported of them and
//! of the templates they share, as `admin/Sites.svelte`.
use runique::prelude::*;

use super::{
    console::Console,
    figures::{StillFigure, ZONE},
    visit::Visit,
};
use crate::{
    administration::community_sites as reported,
    pages::dashboard::{
        community::site::reasons::reasons,
        shared::{
            local_dates::{LocalDate, Written},
            measures::PageTab,
            page_links::query_of,
            route_answers::{query_in, read_long_answer_or_say},
            translated_texts::{Texts, counted, number, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/administration/community_sites.html";
const PATH: &str = "/admin/sites";
const API: &str = "/api/admin/sites";
const OPEN: &str = "OPEN";
const STATUSES: [(&str, &str); 4] = [
    (OPEN, "ste_admin_open"),
    ("RESOLVED", "ste_admin_resolved"),
    ("DISMISSED", "ste_admin_dismissed"),
    ("ALL", "ste_admin_all"),
];
const REASONS: [(&str, &str); 5] = [
    ("scam", "ste_report_scam"),
    ("illegal", "ste_report_illegal"),
    ("hate", "ste_report_hate"),
    ("impersonation", "ste_report_impersonation"),
    ("other", "ste_report_other"),
];

const TEXTS: &[&str] = &[
    "cns_actions",
    "cns_col_state",
    "cns_search_clear",
    "cns_site_content",
    "cns_site_figures",
    "cns_site_received",
    "cns_site_report",
    "cns_site_site",
    "common_cancel",
    "common_close",
    "ste_admin_dismiss",
    "ste_admin_is_suspended",
    "ste_admin_no_reports",
    "ste_admin_no_templates",
    "ste_admin_reason",
    "ste_admin_reopen",
    "ste_admin_reports",
    "ste_admin_resolve",
    "ste_admin_search",
    "ste_admin_search_button",
    "ste_admin_sites",
    "ste_admin_suspend",
    "ste_admin_suspend_desc",
    "ste_admin_suspended",
    "ste_admin_template_hidden",
    "ste_admin_template_hide",
    "ste_admin_template_show",
    "ste_admin_templates",
    "ste_admin_templates_desc",
    "ste_admin_unsuspend",
    "ste_admin_unsuspended",
    "ste_site_offline",
    "ste_site_online",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The status of the reports shown.
    reports: String,
    /// The sites looked for.
    q: String,
}

#[derive(Deserialize)]
struct Reports {
    reports: Vec<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    site_id: String,
    path: String,
    reason: String,
    details: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    site: Option<ReportedSite>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportedSite {
    slug: String,
    suspended_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct Templates {
    templates: Vec<Shared>,
}

/// A template of the gallery, reported or hidden.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shared {
    id: String,
    name: String,
    author_guild_id: String,
    hidden: bool,
    reporter_ids: Vec<String>,
    uses: i64,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Sites {
    sites: Vec<Site>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Site {
    id: String,
    guild_id: String,
    guild_name: Option<String>,
    slug: String,
    published: bool,
    suspended_at: Option<DateTime<Utc>>,
    suspended_reason: Option<String>,
    #[serde(rename = "_count")]
    count: Count,
}

#[derive(Deserialize)]
struct Count {
    pages: i64,
    reports: i64,
}

/// What `pages/administration/community_sites.html` shows.
#[derive(Serialize)]
struct SitesPage {
    /// Why some of it is missing.
    failures: Vec<String>,
    figures: Vec<StillFigure>,
    statuses: Vec<PageTab>,
    /// Kept by a search of the sites.
    status: &'static str,
    reports: Vec<ReportRow>,
    templates: Vec<TemplateRow>,
    asked: String,
    count: String,
    sites: Vec<SiteRow>,
    /// Where `{slug}` is the site suspended.
    suspend_title: String,
    reasons: String,
    text: Texts,
}

#[derive(Serialize)]
struct ReportRow {
    id: String,
    site_id: String,
    slug: String,
    reason: String,
    path: String,
    details: Option<String>,
    is_open: bool,
    is_suspended: bool,
    date: LocalDate,
}

#[derive(Serialize)]
struct TemplateRow {
    id: String,
    name: String,
    about: String,
    is_hidden: bool,
    date: LocalDate,
}

#[derive(Serialize)]
struct SiteRow {
    id: String,
    slug: String,
    server: String,
    is_online: bool,
    is_suspended: bool,
    suspended_for: Option<String>,
    content: String,
}

pub async fn community_sites(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let status = status_named(&asked.reports);
    let search = asked.q.trim();
    let sites = format!("{API}{}", query_of(&[("q", search)]));
    let reports = async {
        let asked = query_in(&format!("{API}/reports?status={status}"))?;
        reported::read_reports(visit.engine(), visit.signed_in(), asked).await
    };
    let templates = reported::read_reported_templates(visit.engine(), visit.signed_in());
    let (reports, templates, sites) = tokio::join!(
        read_long_answer_or_say::<Reports>(reports),
        read_long_answer_or_say::<Templates>(templates),
        visit.ask_bot_or_say::<Sites>(&sites),
    );
    let mut failures = Vec::new();
    let reports = or_none(reports.map(|read| read.reports), &mut failures);
    let templates = or_none(templates.map(|read| read.templates), &mut failures);
    let sites = or_none(sites.map(|read| read.sites), &mut failures);

    let console = Console::of(&visit.session, PATH).described(text("ste_admin_desc"));
    let suspended = sites.iter().filter(|site| site.suspended_at.is_some());
    let online = sites.iter().filter(|site| site.is_online());
    let page = SitesPage {
        failures,
        figures: vec![
            StillFigure::count("ste_admin_reports", reports.len()),
            StillFigure::count("ste_admin_sites", sites.len()),
            StillFigure::count("ste_site_online", online.count()),
            StillFigure::count("cns_site_suspended", suspended.count()),
        ],
        statuses: STATUSES
            .into_iter()
            .map(|(one, name)| {
                let reports = if one == OPEN { "" } else { one };
                let query = query_of(&[("reports", reports), ("q", search)]);
                PageTab {
                    label: text(name),
                    icon: "",
                    href: format!("{PATH}{query}"),
                    active: one == status,
                }
            })
            .collect(),
        status,
        count: counted(
            sites.len() as i64,
            "cns_site_count_one",
            "cns_site_count_many",
        ),
        asked: search.to_string(),
        reports: reports.into_iter().map(ReportRow::of).collect(),
        templates: templates.into_iter().map(TemplateRow::of).collect(),
        sites: sites.into_iter().map(SiteRow::of).collect(),
        suspend_title: text("ste_admin_suspend_title"),
        reasons: reasons(),
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "sites", &page).await
}

/// The open ones without any.
fn status_named(name: &str) -> &'static str {
    let known = STATUSES.into_iter().find(|(status, _)| *status == name);
    known.map_or(OPEN, |(status, _)| status)
}

fn or_none<T>(read: Result<Vec<T>, String>, failures: &mut Vec<String>) -> Vec<T> {
    read.unwrap_or_else(|why| {
        if !failures.contains(&why) {
            failures.push(why);
        }
        Vec::new()
    })
}

fn instant(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}

impl Site {
    fn is_online(&self) -> bool {
        self.published && self.suspended_at.is_none()
    }
}

impl ReportRow {
    fn of(report: Report) -> Self {
        let reason = REASONS.into_iter().find(|(code, _)| *code == report.reason);
        let site = report.site.as_ref();
        Self {
            is_open: report.status == OPEN,
            is_suspended: site.is_some_and(|site| site.suspended_at.is_some()),
            slug: site.map(|site| site.slug.clone()).unwrap_or_default(),
            date: instant(&report.created_at),
            reason: reason.map_or(report.reason, |(_, name)| text(name)),
            details: report.details.filter(|details| !details.is_empty()),
            id: report.id,
            site_id: report.site_id,
            path: report.path,
        }
    }
}

impl TemplateRow {
    fn of(template: Shared) -> Self {
        Self {
            about: text_with(
                "ste_admin_template_meta",
                &[
                    ("reports", &number(template.reporter_ids.len() as i64)),
                    ("uses", &number(template.uses)),
                    ("guild", &template.author_guild_id),
                ],
            ),
            is_hidden: template.hidden,
            date: instant(&template.created_at),
            id: template.id,
            name: template.name,
        }
    }
}

impl SiteRow {
    fn of(site: Site) -> Self {
        let pages = number(site.count.pages);
        let reports = number(site.count.reports);
        Self {
            is_online: site.is_online(),
            is_suspended: site.suspended_at.is_some(),
            suspended_for: site.suspended_reason.filter(|reason| !reason.is_empty()),
            content: format!(
                "{} · {}",
                text_with("ste_admin_pages", &[("count", &pages)]),
                text_with("ste_admin_open_reports", &[("count", &reports)]),
            ),
            server: site.guild_name.unwrap_or(site.guild_id),
            id: site.id,
            slug: site.slug,
        }
    }
}
