//! The pages, in the order of the menu.
use std::collections::HashMap;

use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::Serialize;

use super::Asked;
use crate::saved::{PageSummary, SiteState};
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{date_and_time, day, text, text_with},
};

/// The wiki isn't walked deeper.
const DEEPEST: usize = 8;

#[derive(Serialize)]
pub(super) struct PageList<'a> {
    /// `PAGE`, `WIKI` or `BLOG`.
    kind: &'static str,
    pub(super) title: String,
    description: String,
    new_label: String,
    search: &'a str,
    /// The same view without its search.
    unfiltered: String,
    rows: Vec<Row<'a>>,
    /// The wiki pages a new one can go under.
    parents: Vec<Parent<'a>>,
}

#[derive(Serialize)]
struct Row<'a> {
    id: &'a str,
    title: &'a str,
    is_home: bool,
    /// `/slug · tags · 21/12/2026`.
    said: String,
    depth: usize,
    visibility: Visibility,
    status: Status,
    edits: String,
    /// The ids of its siblings, in the order they have once it went up, or down;
    /// `None` at the edge, in the blog and in a search.
    up: Option<String>,
    down: Option<String>,
    can_be_home: bool,
    /// Where the visitors read it, once published.
    public_url: Option<String>,
    delete_question: String,
}

#[derive(Serialize)]
struct Visibility {
    icon: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Status {
    label: String,
    /// `info`, `muted`, `warning` or `ok`.
    tone: &'static str,
}

#[derive(Serialize)]
struct Parent<'a> {
    id: &'a str,
    title: &'a str,
}

/// Those `kind` shows for the `search`, each with its depth.
fn shown_pages<'a>(
    pages: &[&'a PageSummary],
    kind: &str,
    search: &str,
) -> Vec<(&'a PageSummary, usize)> {
    if !search.is_empty() {
        let found = pages.iter().filter(|page| {
            page.title.to_lowercase().contains(search) || page.slug.contains(search)
        });
        found.map(|page| (*page, 0)).collect()
    } else if kind == "WIKI" {
        let mut tree = Vec::new();
        collect_pages_under(pages, None, 0, &mut tree);
        tree
    } else {
        let mut ordered = pages.to_vec();
        if kind == "BLOG" {
            ordered.sort_by(|one, other| publication_date(other).cmp(publication_date(one)));
        } else {
            ordered.sort_by_key(|page| page.sort_order);
        }
        ordered.into_iter().map(|page| (page, 0)).collect()
    }
}

pub(super) fn page_list<'a>(
    state: &'a SiteState,
    kind: &'static str,
    here: String,
    asked: &Asked<'a>,
) -> PageList<'a> {
    let pages: Vec<&PageSummary> = state
        .pages
        .iter()
        .filter(|page| page.kind == kind)
        .collect();
    let search = asked.search.trim().to_lowercase();
    let shown = shown_pages(&pages, kind, &search);
    let site = state.site.as_ref();
    let home = site.and_then(|site| site.home_page_id.as_deref());
    let base = site.map_or_else(String::new, |site| {
        format!("{}{}", state.base_url, site.slug)
    });
    let siblings = if kind != "BLOG" && search.is_empty() {
        siblings_in(&pages, kind)
    } else {
        HashMap::new()
    };
    let rows = shown
        .into_iter()
        .map(|(page, depth)| {
            let is_home = home == Some(page.id.as_str());
            let beside = siblings.get(&level_of(page, kind));
            let moved = |by: isize| moved_among(beside?, page, by);
            Row {
                id: &page.id,
                title: &page.title,
                is_home,
                said: page_status_text(page, asked.zone),
                depth,
                visibility: visibility_of(&page.visibility),
                status: status_of(page, asked.zone),
                edits: link_to(asked.guild_id, &format!("/site/edit/{}", page.id)),
                up: moved(-1),
                down: moved(1),
                can_be_home: kind == "PAGE" && !is_home && state.rights.manage,
                public_url: page.published_at.map(|_| {
                    if is_home {
                        base.clone()
                    } else {
                        match kind {
                            "WIKI" => format!("{base}/wiki/{}", page.slug),
                            "BLOG" => format!("{base}/blog/{}", page.slug),
                            _ => format!("{base}/{}", page.slug),
                        }
                    }
                }),
                delete_question: format!(
                    "{}\n\n{}",
                    text("ste_delete_page_title"),
                    text_with("ste_delete_page_confirm", &[("title", &page.title)])
                ),
            }
        })
        .collect();
    let (title, description, new_label) = match kind {
        "WIKI" => ("ste_kind_wiki", "ste_wiki_desc", "ste_new_wiki_page"),
        "BLOG" => ("ste_kind_blog", "ste_blog_desc", "ste_new_article"),
        _ => ("ste_kind_pages", "ste_pages_desc", "ste_new_page"),
    };
    PageList {
        kind,
        title: text(title),
        description: text(description),
        new_label: text(new_label),
        search: asked.search,
        unfiltered: here,
        rows,
        parents: if kind == "WIKI" {
            pages
                .iter()
                .map(|page| Parent {
                    id: &page.id,
                    title: &page.title,
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// When an article came out, or was last edited before that.
fn publication_date(page: &PageSummary) -> &str {
    page.first_published_at
        .as_deref()
        .unwrap_or(&page.updated_at)
}

/// The pages under `parent`, each followed by its own. A page whose parent is
/// gone counts as a root.
fn collect_pages_under<'a>(
    pages: &[&'a PageSummary],
    parent: Option<&str>,
    depth: usize,
    tree: &mut Vec<(&'a PageSummary, usize)>,
) {
    let known = |id: &str| pages.iter().any(|page| page.id == id);
    let mut children: Vec<&PageSummary> = pages
        .iter()
        .filter(|page| page.parent_id.as_deref().filter(|id| known(id)) == parent)
        .copied()
        .collect();
    children.sort_by_key(|page| page.sort_order);
    for page in children {
        tree.push((page, depth));
        if depth < DEEPEST {
            collect_pages_under(pages, Some(&page.id), depth + 1, tree);
        }
    }
}

/// The parent whose pages `page` is ordered among: only the wiki has some.
fn level_of<'a>(page: &'a PageSummary, kind: &str) -> Option<&'a str> {
    page.parent_id.as_deref().filter(|_| kind == "WIKI")
}

/// The ids of the pages of each level, in their order.
fn siblings_in<'a>(
    pages: &[&'a PageSummary],
    kind: &str,
) -> HashMap<Option<&'a str>, Vec<&'a str>> {
    let mut ordered = pages.to_vec();
    ordered.sort_by_key(|page| page.sort_order);
    let mut levels: HashMap<_, Vec<&str>> = HashMap::new();
    for page in ordered {
        let level = levels.entry(level_of(page, kind)).or_default();
        level.push(&page.id);
    }
    levels
}

/// What `POST …/pages/reorder` takes to swap `page` with its neighbour among its
/// `siblings`: all the pages, or those of the same parent in the wiki.
fn moved_among(siblings: &[&str], page: &PageSummary, by: isize) -> Option<String> {
    let at = siblings.iter().position(|id| *id == page.id)?;
    let target = at
        .checked_add_signed(by)
        .filter(|target| *target < siblings.len())?;
    let mut moved = siblings.to_vec();
    moved.swap(at, target);
    Some(moved.join(","))
}

fn page_status_text(page: &PageSummary, zone: &Tz) -> String {
    let mut said = vec![format!("/{}", page.slug)];
    if !page.tags.is_empty() {
        said.push(page.tags.join(", "));
    }
    if let Ok(date) = page.updated_at.parse::<DateTime<Utc>>() {
        said.push(day(&date, zone));
    }
    said.join(" · ")
}

fn visibility_of(visibility: &str) -> Visibility {
    let (icon, label) = match visibility {
        "MEMBERS" => ("users", "ste_vis_members"),
        "ROLES" => ("tag", "ste_vis_roles"),
        "STAFF" => ("shield", "ste_vis_staff"),
        _ => ("globe", "ste_vis_public"),
    };
    Visibility {
        icon,
        label: text(label),
    }
}

fn status_of(page: &PageSummary, zone: &Tz) -> Status {
    if let Some(date) = &page.scheduled_at {
        let date = date_and_time(date, zone);
        Status {
            label: text_with("ste_status_scheduled", &[("date", &date)]),
            tone: "info",
        }
    } else if page.published_at.is_none() {
        Status {
            label: text("ste_status_draft"),
            tone: "muted",
        }
    } else if page.has_unpublished_changes {
        Status {
            label: text("ste_status_changes"),
            tone: "warning",
        }
    } else {
        Status {
            label: text("ste_status_published"),
            tone: "ok",
        }
    }
}
