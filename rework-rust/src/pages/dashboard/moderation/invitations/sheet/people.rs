//! Who came by this invitation.
use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Opened;
use crate::saved::Join;
use dashboard_frame::people::shown_members::ShownMember;
use tools::writing::translated_texts::{date_and_time, day, number, text, text_with};

pub(super) const LATEST_JOINS: usize = 5;

const JOINS_PER_PAGE: usize = 25;

pub(super) const GHOSTS: [(&str, &str); 5] = [
    ("ACTIVE", "d7_inv_ghost_active"),
    ("SPECTATOR", "d7_inv_ghost_spectator"),
    ("INACTIVE", "d7_inv_ghost_inactive"),
    ("NEW", "d7_inv_ghost_new"),
    ("UNKNOWN", "d7_inv_ghost_unknown"),
];

#[derive(Serialize)]
pub(super) struct People {
    search: String,
    /// The rest of the address, kept by the form of the filters.
    kept: Vec<Kept>,
    statuses: Vec<Option3>,
    sorts: Vec<Option3>,
    entries: String,
    rows: Vec<PersonRow>,
    page: Option<Pages>,
    /// Every row the filters keep, for the exports.
    export: Vec<PersonExport>,
    pub(super) file: String,
}

#[derive(Serialize)]
struct Kept {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct Option3 {
    value: &'static str,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct PersonRow {
    member: ShownMember,
    joined: String,
    messages: String,
    has_left: bool,
}

#[derive(Serialize)]
struct Pages {
    said: String,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
struct PersonExport {
    utilisateur: String,
    id: String,
    arrive_le: String,
    parti_le: String,
    statut: String,
    messages: i64,
}

pub(super) fn optional_day(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    at.map_or_else(|| text("d7_never"), |at| day(&at, zone))
}

const STATUSES: [(&str, &str); 3] = [
    ("all", "d7_inv_filter_all"),
    ("present", "d7_inv_present"),
    ("left", "d7_inv_left"),
];

const SORTS: [(&str, &str); 3] = [
    ("recent", "d7_inv_sort_recent"),
    ("oldest", "d7_inv_sort_oldest"),
    ("messages", "d7_inv_sort_messages"),
];

/// The one of `offered` that is asked, the first otherwise.
fn picked_in(offered: &[(&'static str, &str)], asked: Option<&str>) -> &'static str {
    let mut values = offered.iter().map(|(value, _)| *value);
    values
        .find(|value| asked == Some(*value))
        .unwrap_or(offered[0].0)
}

fn options(offered: &[(&'static str, &str)], picked: &str) -> Vec<Option3> {
    let offered = offered.iter();
    offered
        .map(|(value, label)| Option3 {
            value,
            label: text(label),
            picked: *value == picked,
        })
        .collect()
}

/// Those of `joins` that `status` and `query` keep, in the order of `sort`.
fn kept_joins(joins: Vec<Join>, query: &str, status: &str, sort: &str) -> Vec<Join> {
    let mut kept: Vec<Join> = joins
        .into_iter()
        .filter(|join| match status {
            "present" => join.left_at.is_none(),
            "left" => join.left_at.is_some(),
            _ => true,
        })
        .filter(|join| {
            query.is_empty()
                || join.user_tag.to_lowercase().contains(query)
                || join.user_id.contains(query)
        })
        .collect();
    kept.sort_by(|a, b| match sort {
        "messages" => b.message_count.cmp(&a.message_count),
        "oldest" => a.joined_at.cmp(&b.joined_at),
        _ => b.joined_at.cmp(&a.joined_at),
    });
    kept
}

pub(super) fn people(joins: Vec<Join>, at: &Opened) -> People {
    let asked = at.asked;
    let search = asked.one("jq").unwrap_or_default().trim().to_string();
    let status = picked_in(&STATUSES, asked.one("jstatus"));
    let sort = picked_in(&SORTS, asked.one("jsort"));
    let kept = kept_joins(joins, &search.to_lowercase(), status, sort);
    let pages = kept.len().div_ceil(JOINS_PER_PAGE).max(1);
    let page = asked
        .one("jpage")
        .and_then(|page| page.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, pages);
    let page_at = |page: usize| {
        let written = page.to_string();
        asked.with(at.here, &[("jpage", Some(written.as_str()))])
    };
    People {
        statuses: options(&STATUSES, status),
        sorts: options(&SORTS, sort),
        entries: text_with("d7_inv_entries", &[("count", &kept.len().to_string())]),
        rows: kept
            .iter()
            .skip((page - 1) * JOINS_PER_PAGE)
            .take(JOINS_PER_PAGE)
            .map(|join| PersonRow {
                member: at.members.show(
                    &join.user_id,
                    Some(&join.user_tag),
                    join.avatar_url.as_deref(),
                ),
                joined: joined_on(join, at.zone),
                messages: number(join.message_count),
                has_left: join.left_at.is_some(),
            })
            .collect(),
        page: (pages > 1).then(|| Pages {
            said: text_with(
                "d7_inv_page_of",
                &[
                    ("current", &page.to_string()),
                    ("total", &pages.to_string()),
                ],
            ),
            previous: (page > 1).then(|| page_at(page - 1)),
            next: (page < pages).then(|| page_at(page + 1)),
        }),
        export: kept
            .into_iter()
            .map(|join| PersonExport::of(join, at.zone))
            .collect(),
        file: format!("invites_{}", at.code),
        kept: asked
            .kept(&["jq", "jstatus", "jsort", "jpage"])
            .into_iter()
            .map(|(name, value)| Kept { name, value })
            .collect(),
        search,
    }
}

fn joined_on(join: &Join, zone: &Tz) -> String {
    let joined = join.joined_at;
    joined.map_or_else(|| text("d7_unknown"), |date| date_and_time(&date, zone))
}

impl PersonExport {
    fn of(join: Join, zone: &Tz) -> Self {
        Self {
            arrive_le: joined_on(&join, zone),
            parti_le: join
                .left_at
                .map(|left| date_and_time(&left, zone))
                .unwrap_or_default(),
            statut: text(if join.left_at.is_some() {
                "d7_inv_left"
            } else {
                "d7_inv_present"
            }),
            messages: join.message_count,
            utilisateur: join.user_tag,
            id: join.user_id,
        }
    }
}
