//! The tab « Historique »: the sanctions, searched, filtered by column and
//! sorted on several, as `filterSort.ts`. The page is read again for each
//! change: the address keeps them all.
mod asked;
mod rows;

use std::cmp::Ordering;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    labels::{duration_label, status_label, type_label},
    saved::{Report, Sanction, Saved},
};
use asked::{FILTERED, SORTED};
use dashboard_frame::{people::shown_members::MemberFiles, visit::network_origins::NetworkOrigins};
use rows::{Column, Row, compare, options_of, report_action, value_of};
use tools::writing::translated_texts::{text, text_with};

pub use asked::Asked;

/// What opens the dossier of a sanction, and the form of its report.
pub const DOSSIER: [&str; 2] = ["sanction", "edit"];

#[derive(Serialize)]
pub struct History<'a> {
    search: String,
    /// The sorts, kept by the form of the filters: `date.desc`.
    sorts: Vec<String>,
    /// `sc_entries_count`, the shown and the whole.
    count: String,
    /// The address without filters, when some are on.
    reset: Option<String>,
    columns: Vec<Column>,
    rows: Vec<Row<'a>>,
    /// None at all, or none that the filters keep.
    empty: Option<String>,
    /// The rows, as the export writes them: the columns in a sheet, the
    /// sanctions themselves in JSON.
    export: Vec<Exported<'a>>,
    raw: Vec<&'a Sanction>,
}

#[derive(Serialize)]
struct Exported<'a> {
    id: &'a str,
    date: String,
    kind: String,
    status: String,
    target: &'a str,
    target_id: &'a str,
    moderator: &'a str,
    reason: &'a str,
    duration: String,
}

impl<'a> Exported<'a> {
    fn of(sanction: &'a Sanction) -> Self {
        Self {
            id: &sanction.id,
            date: sanction
                .created_at
                .to_rfc3339_opts(runique::chrono::SecondsFormat::Millis, true),
            kind: type_label(&sanction.kind, sanction.weight),
            status: status_label(&sanction.status),
            target: &sanction.target_tag,
            target_id: &sanction.target_user_id,
            moderator: &sanction.moderator_tag,
            reason: &sanction.reason,
            duration: duration_label(sanction.duration_seconds),
        }
    }
}

/// The values picked in each column that filters.
type Picks<'a> = Vec<(&'static str, Vec<&'a str>)>;

/// Those `search` and `picks` keep, in the order of `sorts`.
fn kept<'a>(
    sanctions: &'a [Sanction],
    search: &str,
    picks: &Picks<'_>,
    sorts: &[(String, bool)],
) -> Vec<&'a Sanction> {
    let is_found = |sanction: &Sanction| {
        let holds = |value: &str| value.to_lowercase().contains(search);
        search.is_empty()
            || holds(&sanction.kind)
            || holds(&sanction.target_tag)
            || holds(&sanction.moderator_tag)
            || holds(&sanction.reason)
            || holds(&status_label(&sanction.status))
    };
    let is_picked = |sanction: &Sanction| {
        picks
            .iter()
            .all(|(key, values)| values.is_empty() || values.contains(&value_of(sanction, key)))
    };
    let mut kept: Vec<&Sanction> = sanctions
        .iter()
        .filter(|sanction| is_found(sanction) && is_picked(sanction))
        .collect();
    kept.sort_by(|left, right| {
        sorts
            .iter()
            .map(|(field, rises)| {
                let order = compare(left, right, field);
                if *rises { order } else { order.reverse() }
            })
            .find(|order| *order != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    });
    kept
}

impl Column {
    fn of(
        (field, label): (&'static str, &str),
        sanctions: &[Sanction],
        picks: &Picks<'_>,
        sorts: &[(String, bool)],
        asked: &Asked,
        here: &str,
    ) -> Self {
        let at = sorts.iter().position(|(sorted, _)| sorted == field);
        let mut next = sorts.to_vec();
        match at {
            Some(at) => next[at].1 = !next[at].1,
            None => next.push((String::from(field), true)),
        }
        let direction = at.map_or("", |at| if sorts[at].1 { "asc" } else { "desc" });
        // A column filters under the key that is its name.
        let options = picks
            .iter()
            .find(|(key, _)| *key == field)
            .map(|(key, picked)| options_of(sanctions, key, picked))
            .unwrap_or_default();
        let picked_count = options.iter().filter(|option| option.picked).count();
        let shown_label = text(label);
        Self {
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
            searchable: matches!(field, "target" | "moderator") || options.len() >= 8,
            filter_title: match picked_count {
                0 => text("csf_filter_column"),
                1 => text_with("csf_active_one", &[("count", "1")]),
                count => text_with("csf_active_other", &[("count", &count.to_string())]),
            },
            picked: picked_count,
            options,
        }
    }
}

impl<'a> History<'a> {
    pub fn of(
        saved: &'a Saved,
        asked: &Asked,
        here: &str,
        viewer: &str,
        members: &MemberFiles,
        origins: &NetworkOrigins,
        zone: &Tz,
    ) -> Self {
        let (sanctions, reports) = (&saved.sanctions, &saved.sanction_reports);
        let search = asked.one("q").unwrap_or_default();
        let searched = search.trim().to_lowercase();
        let picks: Picks<'_> = FILTERED
            .iter()
            .map(|(key, _)| (*key, asked.all(key)))
            .collect();
        let sorts = asked.sorts();
        let sorted = kept(sanctions, &searched, &picks, &sorts);
        let is_default_sort = sorts.len() == 1 && sorts[0].0 == "date" && !sorts[0].1;
        let has_filters = !searched.is_empty()
            || picks.iter().any(|(_, values)| !values.is_empty())
            || !is_default_sort;
        // The first report of a sanction is the one shown.
        let mut report_of: HashMap<&str, &Report> = HashMap::with_capacity(reports.len());
        for report in reports {
            if let Some(id) = &report.sanction_id {
                report_of.entry(id).or_insert(report);
            }
        }
        let rows: Vec<Row> = sorted
            .iter()
            .map(|sanction| {
                let report = report_of.get(sanction.id.as_str()).copied();
                let dossier = asked.with(here, "sanction", &sanction.id);
                let action = report_action(sanction, report, viewer, dossier);
                Row::of(sanction, action, members, origins, zone)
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
            search: search.to_string(),
            sorts: asked.all("sort").into_iter().map(str::to_string).collect(),
            count: text_with(
                "sc_entries_count",
                &[
                    ("a", &rows.len().to_string()),
                    ("b", &sanctions.len().to_string()),
                ],
            ),
            reset: has_filters.then(|| here.to_string()),
            columns: SORTED
                .into_iter()
                .map(|column| Column::of(column, sanctions, &picks, &sorts, asked, here))
                .collect(),
            export: sorted
                .iter()
                .map(|sanction| Exported::of(sanction))
                .collect(),
            raw: sorted,
            rows,
            empty,
        }
    }
}
