//! The overview of the site, as `SiteOverview.svelte`: whether it is online,
//! its address, how much it holds, the pages left to take up again, and the
//! member's own card on the team page.
use runique::chrono_tz::Tz;
use runique::prelude::Serialize;

use super::traffic::Traffic;
use crate::saved::{PageSummary, SiteState, StaffProfile};
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{date_and_time, number, text, text_with},
};

/// The most pages offered to take up again.
const MOST_RESUMED: usize = 6;

#[derive(Serialize)]
pub struct Overview<'a> {
    /// Offers the gallery to a site that never took a template from it.
    offers_gallery: bool,
    launch: Option<Launch<'a>>,
    url: String,
    is_published: bool,
    is_suspended: bool,
    may_manage: bool,
    counts: Vec<Count>,
    resumed: Vec<Resumed<'a>>,
    profile: Option<Profile>,
    pub traffic: Option<Traffic>,
}

/// The site isn't online yet: what putting it online takes.
#[derive(Serialize)]
struct Launch<'a> {
    /// Why it can't be published; empty when it can.
    refusal: String,
    preview_url: Option<&'a str>,
    needs_plan: bool,
}

#[derive(Serialize)]
struct Count {
    value: String,
    label: String,
}

/// A draft, edits left unpublished, or a page that waits for its date.
#[derive(Serialize)]
struct Resumed<'a> {
    title: &'a str,
    href: String,
    /// `Wiki · Brouillon`.
    said: String,
}

#[derive(Serialize)]
struct Profile {
    bio: String,
    is_hidden: bool,
}

pub fn overview<'a>(
    state: &'a SiteState,
    guild_id: &str,
    profile: Option<StaffProfile>,
    zone: &Tz,
) -> Option<Overview<'a>> {
    let site = state.site.as_ref()?;
    let may_manage = state.rights.manage;
    let is_suspended = site.suspended_at.is_some();
    let count = |kind: &str| {
        let pages = state.pages.iter().filter(|page| page.kind == kind).count();
        number(pages as i64)
    };
    let mut counts = vec![Count {
        value: count("PAGE"),
        label: text("ste_kind_pages"),
    }];
    if state.modules.site_wiki {
        counts.push(Count {
            value: count("WIKI"),
            label: text("ste_kind_wiki"),
        });
    }
    if state.modules.site_blog {
        counts.push(Count {
            value: count("BLOG"),
            label: text("ste_kind_blog"),
        });
    }
    let mut resumed: Vec<&PageSummary> = state
        .pages
        .iter()
        .filter(|page| page.has_unpublished_changes || page.scheduled_at.is_some())
        .collect();
    resumed.sort_by(|one, other| other.updated_at.cmp(&one.updated_at));
    Some(Overview {
        offers_gallery: may_manage
            && site.settings.template_id().is_none()
            && !site.settings.template_prompt_dismissed(),
        launch: (!site.published && may_manage).then(|| Launch {
            refusal: if !state.modules.site {
                text("ste_reason_module_off")
            } else if is_suspended {
                text("ste_reason_suspended")
            } else {
                String::new()
            },
            preview_url: state.preview_url.as_deref(),
            needs_plan: !state.modules.site,
        }),
        url: format!("{}{}", state.base_url, site.slug),
        is_published: site.published,
        is_suspended,
        may_manage,
        counts,
        resumed: resumed
            .into_iter()
            .take(MOST_RESUMED)
            .map(|page| Resumed {
                title: &page.title,
                href: link_to(guild_id, &format!("/site/edit/{}", page.id)),
                said: format!("{} · {}", kind_of(page), status_of(page, zone)),
            })
            .collect(),
        profile: profile
            .filter(|profile| profile.is_staff)
            .map(|profile| Profile {
                bio: profile.bio,
                is_hidden: profile.hidden,
            }),
        traffic: None,
    })
}

fn kind_of(page: &PageSummary) -> String {
    text(match page.kind.as_str() {
        "WIKI" => "ste_kind_wiki",
        "BLOG" => "ste_kind_blog",
        _ => "ste_kind_page",
    })
}

fn status_of(page: &PageSummary, zone: &Tz) -> String {
    if let Some(date) = &page.scheduled_at {
        text_with(
            "ste_status_scheduled",
            &[("date", &date_and_time(date, zone))],
        )
    } else if page.published_at.is_some() {
        text("ste_status_changes")
    } else {
        text("ste_status_draft")
    }
}
