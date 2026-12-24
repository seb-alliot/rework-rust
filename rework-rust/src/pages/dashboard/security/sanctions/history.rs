//! The tab « Historique »: the sanctions, searched, filtered by column and
//! sorted on several, as `filterSort.ts`. The page is read again for each
//! change: the address keeps them all.
use std::cmp::Ordering;

use chrono_tz::Tz;
use runique::prelude::*;
use urlencoding::encode;

use super::{
    labels::{duration_label, status_label, type_label},
    saved::{Report, Sanction},
};
use crate::pages::dashboard::shared::{
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{date_and_time, text, text_with},
};

/// The columns that sort: the field and the text of its title.
const SORTED: [(&str, &str); 6] = [
    ("date", "sc_col_date"),
    ("type", "sc_col_type"),
    ("target", "sc_col_target"),
    ("moderator", "sc_col_staff"),
    ("duration", "sc_col_duration"),
    ("status", "sc_col_status"),
];

/// The columns that filter: the key in the address and the column it is.
const FILTERED: [(&str, &str); 4] = [
    ("type", "type"),
    ("target", "target"),
    ("moderator", "moderator"),
    ("status", "status"),
];

/// What opens the dossier of a sanction, and the form of its report.
pub const DOSSIER: [&str; 2] = ["sanction", "edit"];

/// The address's query, as written: a key may come several times.
#[derive(Default)]
pub struct Asked(pub Vec<(String, String)>);

impl Asked {
    pub fn one(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    fn all(&self, key: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
            .collect()
    }

    /// `[("date", false)]`: the field and whether it rises.
    fn sorts(&self) -> Vec<(String, bool)> {
        let asked: Vec<(String, bool)> = self
            .all("sort")
            .into_iter()
            .filter_map(|sort| {
                let (field, direction) = sort.split_once('.')?;
                SORTED
                    .iter()
                    .any(|(known, _)| *known == field)
                    .then(|| (field.to_string(), direction == "asc"))
            })
            .collect();
        if asked.is_empty() {
            vec![("date".to_string(), false)]
        } else {
            asked
        }
    }

    /// The same address, its sorts replaced by `sorts`, without the dossier
    /// opened.
    fn with_sorts(&self, here: &str, sorts: &[(String, bool)]) -> String {
        let kept = self.but(&["sort", "sanction", "edit"]);
        let sorted = sorts.iter().map(|(field, rises)| {
            (
                "sort".to_string(),
                format!("{field}.{}", if *rises { "asc" } else { "desc" }),
            )
        });
        address(here, kept.chain(sorted))
    }

    /// The same address with `key` set to `value`: a dossier, opened.
    pub fn with(&self, here: &str, key: &str, value: &str) -> String {
        let kept = self.but(&DOSSIER);
        address(here, kept.chain([(key.to_string(), value.to_string())]))
    }

    /// The same address without the dossier.
    pub fn closed(&self, here: &str) -> String {
        address(here, self.but(&DOSSIER))
    }

    /// `here`, asked the same.
    pub fn address(&self, here: &str) -> String {
        address(here, self.but(&[]))
    }

    /// The same without `keys`.
    pub fn without(&self, keys: &[&str]) -> Self {
        Self(self.but(keys).collect())
    }

    /// The dossier of the sanction `id`, opened over the same list.
    pub fn opening(&self, id: &str) -> Self {
        let mut asked = self.without(&DOSSIER);
        asked.0.push(("sanction".to_string(), id.to_string()));
        asked
    }

    /// As an address holds it, without its `?`.
    pub fn query(&self) -> String {
        query(self.but(&[]))
    }

    fn but(&self, keys: &[&str]) -> impl Iterator<Item = (String, String)> {
        let kept = self.0.iter();
        kept.filter(move |(name, _)| !keys.contains(&name.as_str()))
            .cloned()
    }
}

fn query(pairs: impl Iterator<Item = (String, String)>) -> String {
    let pairs = pairs.map(|(key, value)| format!("{}={}", encode(&key), encode(&value)));
    pairs.collect::<Vec<_>>().join("&")
}

fn address(here: &str, pairs: impl Iterator<Item = (String, String)>) -> String {
    match query(pairs) {
        query if query.is_empty() => here.to_string(),
        query => format!("{here}?{query}"),
    }
}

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
struct Column {
    field: &'static str,
    label: String,
    /// `asc`, `desc` or none.
    direction: &'static str,
    /// The address once it is sorted, or turned the other way.
    sorts: String,
    sort_title: String,
    /// The values it filters on, when it does.
    options: Vec<Offered>,
    picked: usize,
    filter_title: String,
    /// The title of its panel.
    filter_label: String,
    /// Offers a search among its values.
    searchable: bool,
}

#[derive(Serialize)]
struct Offered {
    value: String,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct Row {
    id: String,
    date: String,
    kind: String,
    archived: Option<String>,
    locked: Option<String>,
    target: ShownMember,
    moderator: ShownMember,
    duration: String,
    status: String,
    status_tone: &'static str,
    report: ReportAction,
    is_archived: bool,
}

#[derive(Serialize)]
struct ReportAction {
    label: String,
    icon: &'static str,
    /// `primary`, `success`, `warning` or `muted`.
    tone: &'static str,
    hint: String,
    /// The dossier's address; none when the report is another's to write.
    href: Option<String>,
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

fn value_of<'a>(sanction: &'a Sanction, key: &str) -> &'a str {
    match key {
        "type" => &sanction.kind,
        "target" => &sanction.target_user_id,
        "moderator" => &sanction.moderator_user_id,
        _ => &sanction.status,
    }
}

fn compare(left: &Sanction, right: &Sanction, field: &str) -> Ordering {
    match field {
        "date" => left.created_at.cmp(&right.created_at),
        "duration" => left
            .duration_seconds
            .unwrap_or(0)
            .cmp(&right.duration_seconds.unwrap_or(0)),
        "type" => left.kind.cmp(&right.kind),
        "status" => left.status.cmp(&right.status),
        "target" => left
            .target_tag
            .to_lowercase()
            .cmp(&right.target_tag.to_lowercase()),
        _ => left
            .moderator_tag
            .to_lowercase()
            .cmp(&right.moderator_tag.to_lowercase()),
    }
}

/// The values a column offers, among all the sanctions, named as shown.
fn options_of(sanctions: &[Sanction], key: &str, picked: &[&str]) -> Vec<Offered> {
    let mut options: Vec<Offered> = Vec::new();
    for sanction in sanctions {
        let value = value_of(sanction, key);
        if options.iter().any(|option| option.value == value) {
            continue;
        }
        let label = match key {
            "type" => type_label(value, None),
            "status" => status_label(value),
            "target" => sanction.target_tag.clone(),
            _ => sanction.moderator_tag.clone(),
        };
        options.push(Offered {
            value: value.to_string(),
            label,
            picked: picked.contains(&value),
        });
    }
    match key {
        "type" | "status" => options.sort_by(|left, right| left.value.cmp(&right.value)),
        _ => options.sort_by_key(|option| option.label.to_lowercase()),
    }
    options
}

/// What the report button of a sanction does: read it, add its proof, write
/// it, or nothing for whom it isn't to write.
fn report_action(
    sanction: &Sanction,
    report: Option<&Report>,
    viewer: &str,
    dossier: String,
) -> ReportAction {
    match report {
        Some(report) if report.lacks_proof() => ReportAction {
            label: text("sc_add_proof"),
            icon: "alert-triangle",
            tone: "warning",
            hint: text("sc_add_proof_hint"),
            href: Some(dossier),
        },
        Some(_) => ReportAction {
            label: text("sc_view_report"),
            icon: "file-text",
            tone: "success",
            hint: text("sc_view_report_hint"),
            href: Some(dossier),
        },
        None if sanction.moderator_user_id == viewer => ReportAction {
            label: text("sc_create_report"),
            icon: "plus",
            tone: "primary",
            hint: text("sc_create_report_hint"),
            href: Some(dossier),
        },
        None => ReportAction {
            label: text("sc_report_reserved"),
            icon: "lock",
            tone: "muted",
            hint: text("sc_report_reserved_hint"),
            href: None,
        },
    }
}
