//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    OPEN, REASONS, STATUSES,
    bot_answers::{Report, Shared, Site},
};
use crate::layout::figures::{StillFigure, ZONE};
use pages_core::dashboard::shared::{
    figures::measures::PageTab,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, number, text, text_with},
    },
};

#[derive(Deserialize)]
pub(super) struct Count {
    pages: i64,
    pub(super) reports: i64,
}

/// What `pages/administration/community_sites.html` shows.
#[derive(Serialize)]
pub(super) struct SitesPage {
    /// Why some of it is missing.
    pub(super) failures: Vec<String>,
    pub(super) figures: Vec<StillFigure>,
    pub(super) statuses: Vec<PageTab>,
    /// Kept by a search of the sites.
    pub(super) status: &'static str,
    pub(super) reports: Vec<ReportRow>,
    pub(super) templates: Vec<TemplateRow>,
    pub(super) asked: String,
    pub(super) count: String,
    pub(super) sites: Vec<SiteRow>,
    /// Where `{slug}` is the site suspended.
    pub(super) suspend_title: String,
    pub(super) reasons: String,
    pub(super) text: Texts,
}

#[derive(Serialize)]
pub(super) struct ReportRow {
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
pub(super) struct TemplateRow {
    id: String,
    name: String,
    about: String,
    is_hidden: bool,
    date: LocalDate,
}

#[derive(Serialize)]
pub(super) struct SiteRow {
    id: String,
    slug: String,
    server: String,
    is_online: bool,
    is_suspended: bool,
    suspended_for: Option<String>,
    content: String,
}

/// The open ones without any.
pub(super) fn status_named(name: &str) -> &'static str {
    let known = STATUSES.into_iter().find(|(status, _)| *status == name);
    known.map_or(OPEN, |(status, _)| status)
}

pub(super) fn or_none<T>(read: Result<Vec<T>, String>, failures: &mut Vec<String>) -> Vec<T> {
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

impl ReportRow {
    pub(super) fn of(report: Report) -> Self {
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
    pub(super) fn of(template: Shared) -> Self {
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
    pub(super) fn of(site: Site) -> Self {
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
