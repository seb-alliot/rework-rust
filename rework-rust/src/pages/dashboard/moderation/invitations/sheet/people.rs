//! Who came by this invitation.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::Opened;
use crate::saved::{Details, Join};
use pages_core::dashboard::shared::{
    people::shown_members::ShownMember,
    writing::translated_texts::{date_and_time, day, number, text, text_with},
};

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

pub(super) fn people(details: &Details, at: &Opened) -> People {
    let asked = at.asked;
    let search = asked.one("jq").unwrap_or_default().trim().to_string();
    let query = search.to_lowercase();
    let status = match asked.one("jstatus") {
        Some("present") => "present",
        Some("left") => "left",
        _ => "all",
    };
    let sort = match asked.one("jsort") {
        Some("oldest") => "oldest",
        Some("messages") => "messages",
        _ => "recent",
    };
    let mut kept: Vec<&Join> = details
        .joins
        .iter()
        .filter(|join| match status {
            "present" => join.left_at.is_none(),
            "left" => join.left_at.is_some(),
            _ => true,
        })
        .filter(|join| {
            query.is_empty()
                || join.user_tag.to_lowercase().contains(&query)
                || join.user_id.contains(&query)
        })
        .collect();
    kept.sort_by(|a, b| match sort {
        "messages" => b.message_count.cmp(&a.message_count),
        "oldest" => a.joined_at.cmp(&b.joined_at),
        _ => b.joined_at.cmp(&a.joined_at),
    });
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
    let when = |date: Option<DateTime<Utc>>| {
        date.map_or_else(|| text("d7_unknown"), |date| date_and_time(&date, at.zone))
    };
    let state = |join: &Join| {
        text(if join.left_at.is_some() {
            "d7_inv_left"
        } else {
            "d7_inv_present"
        })
    };
    People {
        statuses: [
            ("all", "d7_inv_filter_all"),
            ("present", "d7_inv_present"),
            ("left", "d7_inv_left"),
        ]
        .iter()
        .map(|(value, label)| Option3 {
            value,
            label: text(label),
            picked: *value == status,
        })
        .collect(),
        sorts: [
            ("recent", "d7_inv_sort_recent"),
            ("oldest", "d7_inv_sort_oldest"),
            ("messages", "d7_inv_sort_messages"),
        ]
        .iter()
        .map(|(value, label)| Option3 {
            value,
            label: text(label),
            picked: *value == sort,
        })
        .collect(),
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
                joined: when(join.joined_at),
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
            .iter()
            .map(|join| PersonExport {
                utilisateur: join.user_tag.clone(),
                id: join.user_id.clone(),
                arrive_le: when(join.joined_at),
                parti_le: join
                    .left_at
                    .map(|left| date_and_time(&left, at.zone))
                    .unwrap_or_default(),
                statut: state(join),
                messages: join.message_count,
            })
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
