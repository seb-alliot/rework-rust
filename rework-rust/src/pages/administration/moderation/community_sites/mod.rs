//! `/admin/sites`: the sites of the communities, what was reported of them and
//! of the templates they share, as `admin/Sites.svelte`.
mod bot_answers;
mod page_content;
mod writes;

use runique::prelude::*;

use administration_frame::{console::Console, figures::StillFigure, visit::Visit};
use administration_moderation::community_sites as reported;
use bot_answers::{Reports, Sites, Templates};
use page_content::{ReportRow, SiteRow, SitesPage, TemplateRow, or_none, status_named};
use tools::{
    answers::route_answers::{query_in, read_long_answer_or_say},
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{counted, text},
    },
};

pub use writes::{decide_report, hide_template, suspend, unsuspend};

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
    "ste_admin_template_hidden",
    "ste_admin_template_hide",
    "ste_admin_template_show",
    "ste_admin_templates",
    "ste_admin_templates_desc",
    "ste_admin_unsuspend",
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

pub async fn community_sites(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let status = status_named(&asked.reports);
    let search = asked.q.trim();
    let sites = async {
        let asked = query_in(&format!("{API}{}", query_of(&[("q", search)])))?;
        reported::read_sites(visit.engine(), visit.signed_in(), asked).await
    };
    let reports = async {
        let asked = query_in(&format!("{API}/reports?status={status}"))?;
        reported::read_reports(visit.engine(), visit.signed_in(), asked).await
    };
    let templates = reported::read_reported_templates(visit.engine(), visit.signed_in());
    let (reports, templates, sites) = tokio::join!(
        read_long_answer_or_say::<Reports>(reports),
        read_long_answer_or_say::<Templates>(templates),
        read_long_answer_or_say::<Sites>(sites),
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
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "sites", &page).await
}
