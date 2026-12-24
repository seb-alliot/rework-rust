//! The tab « Historique »: the sanctions, searched, filtered by column and
//! sorted on several, as `filterSort.ts`. The page is read again for each
//! change: the address keeps them all.
mod asked;
mod rows;

use std::cmp::Ordering;

use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    labels::{duration_label, status_label, type_label},
    saved::{Report, Sanction},
};
use asked::{FILTERED, SORTED};
use pages_core::dashboard::shared::{
    people::shown_members::MemberFiles,
    writing::translated_texts::{date_and_time, text, text_with},
};
use rows::{Column, Row, compare, options_of, report_action, value_of};

pub use asked::Asked;

/// What opens the dossier of a sanction, and the form of its report.
pub const DOSSIER: [&str; 2] = ["sanction", "edit"];

#[derive(Serialize)]
pub struct History {
    search: String,
    /// The sorts, kept by the form of the filters: `date.desc`.
    sorts: Vec<String>,
    /// `sc_entries_count`, the shown and the whole.
    count: String,
    /// The address without filters, when some are on.
    reset: Option<String>,
    columns: Vec<Column>,
    rows: Vec<Row>,
    /// None at all, or none that the filters keep.
    empty: Option<String>,
    /// The rows, as the export writes them: the columns in a sheet, the
    /// sanctions themselves in JSON.
    export: Vec<Exported>,
    raw: Vec<Sanction>,
}

#[derive(Serialize)]
struct Exported {
    id: String,
    date: String,
    kind: String,
    status: String,
    target: String,
    target_id: String,
    moderator: String,
    reason: String,
    duration: String,
}

impl History {
    pub fn of(
        sanctions: &[Sanction],
        reports: &[Report],
        asked: &Asked,
        here: &str,
        viewer: &str,
        members: &MemberFiles,
        zone: &Tz,
    ) -> Self {
        let search = asked.one("q").unwrap_or_default().trim().to_lowercase();
        let picked = |key: &str| asked.all(key);
        let kept: Vec<&Sanction> = sanctions
            .iter()
            .filter(|sanction| {
                search.is_empty()
                    || [
                        sanction.kind.as_str(),
                        &sanction.target_tag,
                        &sanction.moderator_tag,
                        &sanction.reason,
                        &status_label(&sanction.status),
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&search))
            })
            .filter(|sanction| {
                FILTERED.iter().all(|(key, _)| {
                    let values = picked(key);
                    values.is_empty() || values.contains(&value_of(sanction, key))
                })
            })
            .collect();
        let sorts = asked.sorts();
        let mut sorted = kept;
        sorted.sort_by(|left, right| {
            sorts
                .iter()
                .map(|(field, rises)| {
                    let order = compare(left, right, field);
                    if *rises { order } else { order.reverse() }
                })
                .find(|order| *order != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        });
        let is_default_sort = sorts.len() == 1 && sorts[0].0 == "date" && !sorts[0].1;
        let has_filters = !search.is_empty()
            || FILTERED.iter().any(|(key, _)| !picked(key).is_empty())
            || !is_default_sort;
        let columns = SORTED
            .iter()
            .map(|(field, label)| {
                let at = sorts.iter().position(|(sorted, _)| sorted == field);
                let mut next = sorts.clone();
                match at {
                    Some(at) => next[at].1 = !next[at].1,
                    None => next.push((String::from(*field), true)),
                }
                let direction = at
                    .map(|at| if sorts[at].1 { "asc" } else { "desc" })
                    .unwrap_or("");
                let filter = FILTERED
                    .iter()
                    .find(|(_, column)| column == field)
                    .map(|(key, _)| *key);
                let options = filter
                    .map(|key| options_of(sanctions, key, &picked(key)))
                    .unwrap_or_default();
                let picked_count = options.iter().filter(|option| option.picked).count();
                let shown_label = text(label);
                Column {
                    field,
                    filter_label: text_with(
                        "csf_filter_label",
                        &[("label", &shown_label.to_lowercase())],
                    ),
                    label: shown_label,
                    direction,
                    sorts: asked.with_sorts(here, &next),
                    sort_title: text(match direction {
                        "asc" => "mb_sort_asc",
                        "desc" => "mb_sort_desc",
                        _ => "csf_enable_sort",
                    }),
                    searchable: matches!(*field, "target" | "moderator") || options.len() >= 8,
                    filter_title: match picked_count {
                        0 => text("csf_filter_column"),
                        1 => text_with("csf_active_one", &[("count", "1")]),
                        count => text_with("csf_active_other", &[("count", &count.to_string())]),
                    },
                    picked: picked_count,
                    options,
                }
            })
            .collect();
        let rows: Vec<Row> = sorted
            .iter()
            .map(|sanction| {
                let report = reports
                    .iter()
                    .find(|report| report.sanction_id.as_deref() == Some(&sanction.id));
                Row {
                    id: sanction.id.clone(),
                    date: date_and_time(&sanction.created_at, zone),
                    kind: type_label(&sanction.kind, sanction.weight),
                    archived: sanction
                        .archived_at
                        .is_some()
                        .then(|| sanction.archive_reason.clone().unwrap_or_default()),
                    locked: (!sanction.appealable)
                        .then(|| sanction.appeal_lock_reason.clone().unwrap_or_default()),
                    target: members.show(
                        &sanction.target_user_id,
                        Some(&format!("@{}", sanction.target_tag)),
                        None,
                    ),
                    moderator: members.show(
                        &sanction.moderator_user_id,
                        Some(&format!("@{}", sanction.moderator_tag)),
                        None,
                    ),
                    duration: duration_label(sanction.duration_seconds),
                    status: status_label(&sanction.status),
                    status_tone: match sanction.status.as_str() {
                        "ACTIVE" => "warning",
                        "RESOLVED" => "success",
                        _ => "error",
                    },
                    report: report_action(
                        sanction,
                        report,
                        viewer,
                        asked.with(here, "sanction", &sanction.id),
                    ),
                    is_archived: sanction.archived_at.is_some(),
                }
            })
            .collect();
        let empty = if sanctions.is_empty() {
            Some(text("sc_no_sanctions"))
        } else if rows.is_empty() {
            Some(text("sc_no_match_filters"))
        } else {
            None
        };
        Self {
            search: asked.one("q").unwrap_or_default().to_string(),
            sorts: asked.all("sort").into_iter().map(str::to_string).collect(),
            count: text_with(
                "sc_entries_count",
                &[
                    ("a", &rows.len().to_string()),
                    ("b", &sanctions.len().to_string()),
                ],
            ),
            reset: has_filters.then(|| here.to_string()),
            columns,
            export: sorted
                .iter()
                .map(|sanction| Exported {
                    id: sanction.id.clone(),
                    date: sanction
                        .created_at
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                    kind: type_label(&sanction.kind, sanction.weight),
                    status: status_label(&sanction.status),
                    target: sanction.target_tag.clone(),
                    target_id: sanction.target_user_id.clone(),
                    moderator: sanction.moderator_tag.clone(),
                    reason: sanction.reason.clone(),
                    duration: duration_label(sanction.duration_seconds),
                })
                .collect(),
            raw: sorted.iter().map(|sanction| (*sanction).clone()).collect(),
            rows,
            empty,
        }
    }
}
