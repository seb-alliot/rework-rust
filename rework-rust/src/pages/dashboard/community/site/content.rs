//! The content of the site, as `SitePagesList.svelte` and `SiteComments.svelte`:
//! the free pages in the order of the menu, the wiki as a tree, the blog by
//! date, and the comments the moderation held back.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;

use super::saved::{Comment, PageSummary, Rights, SiteState};
use crate::pages::dashboard::shared::{
    page_links::{link_to, query_of},
    translated_texts::{date_and_time, day, text, text_with},
};

/// The wiki isn't walked deeper.
const DEEPEST: usize = 8;
pub const COMMENT_STATUSES: [(&str, &str); 3] = [
    ("PENDING", "ste_comments_pending"),
    ("VISIBLE", "ste_comments_visible"),
    ("HIDDEN", "ste_comments_hidden"),
];

/// The views of the tab: the segment of their address, what the bot calls
/// their pages, their label.
const VIEWS: [(&str, &str, &str); 4] = [
    ("pages", "PAGE", "ste_tab_pages"),
    ("wiki", "WIKI", "ste_tab_wiki"),
    ("blog", "BLOG", "ste_tab_blog"),
    ("commentaires", "", "ste_tab_comments"),
];

#[derive(Serialize)]
pub struct Content {
    /// The views the member can open; shown when there are several.
    views: Vec<View>,
    pages: Option<PageList>,
    pub comments: Option<Comments>,
}

/// A link of `components/actions/filters.html`.
#[derive(Serialize)]
struct View {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct PageList {
    /// `PAGE`, `WIKI` or `BLOG`.
    kind: &'static str,
    title: String,
    description: String,
    new_label: String,
    search: String,
    /// The same view without its search.
    unfiltered: String,
    rows: Vec<Row>,
    /// The wiki pages a new one can go under.
    parents: Vec<Parent>,
    /// Where a new page is edited: `{page.id}` is read in the bot's answer.
    edits_new: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    title: String,
    is_home: bool,
    /// `/slug · tags · 21/12/2026`.
    said: String,
    depth: usize,
    visibility: Visibility,
    status: Status,
    edits: String,
    /// The list of its siblings once it went up, or down, as the bot takes it;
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
struct Parent {
    id: String,
    title: String,
}

#[derive(Serialize)]
pub struct Comments {
    statuses: Vec<View>,
    rows: Vec<CommentRow>,
}

#[derive(Serialize)]
struct CommentRow {
    id: String,
    author: String,
    avatar_url: Option<String>,
    /// `Title of the page · 21/12/2026 18:30`.
    said: String,
    content: String,
    reason: String,
    can_show: bool,
    can_hide: bool,
}

/// What the address asks of the tab.
pub struct Asked<'a> {
    pub search: &'a str,
    pub guild_id: &'a str,
    pub zone: &'a Tz,
}

/// The view the member opens: the one of the address when they may, else the
/// first they may open.
pub fn view_of(segment: &str, state: &SiteState) -> Option<&'static str> {
    let open: Vec<&str> = VIEWS
        .iter()
        .map(|(view, ..)| *view)
        .filter(|view| is_open(view, state))
        .collect();
    let wanted = VIEWS
        .iter()
        .map(|(view, ..)| *view)
        .find(|view| *view == segment)
        .unwrap_or(VIEWS[0].0);
    open.iter()
        .find(|view| **view == wanted)
        .or(open.first())
        .copied()
}

fn is_open(view: &str, state: &SiteState) -> bool {
    let Rights {
        manage,
        wiki,
        blog,
        moderate_comments,
        ..
    } = state.rights;
    match view {
        "wiki" => wiki && state.modules.site_wiki,
        "blog" => blog && state.modules.site_blog,
        "commentaires" => moderate_comments && state.modules.site_blog,
        _ => manage,
    }
}

/// The tab on `view`; its comments are added by `comments`.
pub fn content(state: &SiteState, view: &str, asked: &Asked) -> Content {
    let page_address = link_to(asked.guild_id, "/site");
    let views: Vec<View> = VIEWS
        .iter()
        .filter(|(each, ..)| is_open(each, state))
        .map(|(each, _, label)| View {
            label: text(label),
            href: address_of(&page_address, each),
            active: *each == view,
        })
        .collect();
    let kind = VIEWS
        .iter()
        .find(|(each, kind, _)| *each == view && !kind.is_empty())
        .map(|(_, kind, _)| *kind);
    Content {
        views,
        pages: kind.map(|kind| page_list(state, kind, &address_of(&page_address, view), asked)),
        comments: None,
    }
}

/// The free pages are at the address of the tab; the other views at their own.
fn address_of(page_address: &str, view: &str) -> String {
    if view == VIEWS[0].0 {
        format!("{page_address}/contenu")
    } else {
        format!("{page_address}/{view}")
    }
}

fn page_list(state: &SiteState, kind: &'static str, here: &str, asked: &Asked) -> PageList {
    let pages: Vec<&PageSummary> = state
        .pages
        .iter()
        .filter(|page| page.kind == kind)
        .collect();
    let search = asked.search.trim().to_lowercase();
    let shown: Vec<(&PageSummary, usize)> = if !search.is_empty() {
        let found = pages.iter().filter(|page| {
            page.title.to_lowercase().contains(&search) || page.slug.contains(&search)
        });
        found.map(|page| (*page, 0)).collect()
    } else if kind == "BLOG" {
        let mut dated = pages.clone();
        dated.sort_by(|one, other| written(other).cmp(written(one)));
        dated.into_iter().map(|page| (page, 0)).collect()
    } else if kind == "WIKI" {
        let mut tree = Vec::new();
        walk(&pages, None, 0, &mut tree);
        tree
    } else {
        let mut ordered = pages.clone();
        ordered.sort_by_key(|page| page.sort_order);
        ordered.into_iter().map(|page| (page, 0)).collect()
    };
    let site = state.site.as_ref();
    let home = site.and_then(|site| site.home_page_id.as_deref());
    let base = site.map_or_else(String::new, |site| {
        format!("{}{}", state.base_url, site.slug)
    });
    let can_move = kind != "BLOG" && search.is_empty();
    let rows = shown
        .into_iter()
        .map(|(page, depth)| {
            let is_home = home == Some(page.id.as_str());
            let moved = |by: isize| {
                can_move
                    .then(|| moved_among(&pages, page, kind, by))
                    .flatten()
            };
            Row {
                id: page.id.clone(),
                title: page.title.clone(),
                is_home,
                said: said_of(page, asked.zone),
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
        search: asked.search.to_string(),
        unfiltered: here.to_string(),
        rows,
        parents: if kind == "WIKI" {
            pages
                .iter()
                .map(|page| Parent {
                    id: page.id.clone(),
                    title: page.title.clone(),
                })
                .collect()
        } else {
            Vec::new()
        },
        edits_new: link_to(asked.guild_id, "/site/edit/{page.id}"),
    }
}

/// When an article came out, or was last edited before that.
fn written(page: &PageSummary) -> &str {
    page.first_published_at
        .as_deref()
        .unwrap_or(&page.updated_at)
}

/// The pages under `parent`, each followed by its own. A page whose parent is
/// gone counts as a root.
fn walk<'a>(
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
            walk(pages, Some(&page.id), depth + 1, tree);
        }
    }
}

/// The body of `POST …/pages/reorder` that swaps `page` with its neighbour
/// among its siblings: all the pages, or those of the same parent in the wiki.
fn moved_among(
    pages: &[&PageSummary],
    page: &PageSummary,
    kind: &str,
    by: isize,
) -> Option<String> {
    let mut siblings: Vec<&PageSummary> = pages
        .iter()
        .filter(|each| kind != "WIKI" || each.parent_id == page.parent_id)
        .copied()
        .collect();
    siblings.sort_by_key(|each| each.sort_order);
    let at = siblings.iter().position(|each| each.id == page.id)?;
    let target = at
        .checked_add_signed(by)
        .filter(|target| *target < siblings.len())?;
    siblings.swap(at, target);
    let ids: Vec<&str> = siblings.iter().map(|each| each.id.as_str()).collect();
    Some(json!({ "kind": kind, "ids": ids }).to_string())
}

fn said_of(page: &PageSummary, zone: &Tz) -> String {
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

/// The comments of `status`, as the bot listed them.
pub fn comments(listed: Vec<Comment>, status: &str, here: &str, zone: &Tz) -> Comments {
    Comments {
        statuses: COMMENT_STATUSES
            .iter()
            .map(|(each, label)| View {
                label: text(label),
                href: if *each == COMMENT_STATUSES[0].0 {
                    here.to_string()
                } else {
                    format!("{here}{}", query_of(&[("status", each)]))
                },
                active: *each == status,
            })
            .collect(),
        rows: listed
            .into_iter()
            .map(|comment| CommentRow {
                said: [
                    comment.page.map(|page| page.title),
                    comment.created_at.map(|date| date_and_time(&date, zone)),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
                reason: comment
                    .moderation_reason
                    .as_deref()
                    .map(held_for)
                    .unwrap_or_default(),
                can_show: comment.status != "VISIBLE",
                can_hide: comment.status != "HIDDEN",
                id: comment.id,
                author: comment.author_name,
                avatar_url: comment.author_avatar,
                content: comment.content,
            })
            .collect(),
    }
}

/// Why the moderation held a comment back, from its code.
fn held_for(code: &str) -> String {
    if let Some(domain) = code.strip_prefix("scam_link:") {
        text_with("ste_reason_scam_link", &[("domain", domain)])
    } else if code == "scam_text" {
        text("ste_reason_scam_text")
    } else if let Some(score) = code.strip_prefix("toxicity:") {
        text_with("ste_reason_toxicity", &[("score", score)])
    } else {
        code.to_string()
    }
}
