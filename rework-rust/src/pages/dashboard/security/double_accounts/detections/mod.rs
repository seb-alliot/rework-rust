//! The members the bot suspects of a second account: the 200 it answers,
//! filtered and sorted here, and the report of one of them, with the deep
//! analysis the list leaves out.
mod detection;
mod report;
mod shown_list;

use std::collections::BTreeMap;

use runique::prelude::*;

use super::Asked;
use detection::FAMILIES;
use pages_core::dashboard::shared::{
    forms::shown_choices::Segment,
    people::shown_members::MemberFiles,
    writing::translated_texts::{text, text_with},
};
use shown_list::{Shown, shown_detection, sort_by};

pub use detection::Detection;
pub use report::Report;

/// The sorts, with the direction each starts in: the most worrying or the
/// latest first.
const SORTS: [(&str, &str, &str); 6] = [
    ("score", "da_sort_score", "desc"),
    ("accountAge", "da_sort_account_age", "asc"),
    ("joined", "da_sort_joined", "desc"),
    ("lastSeen", "da_sort_last_seen", "desc"),
    ("messages", "da_sort_messages", "desc"),
    ("name", "da_sort_name", "asc"),
];

/// The filters of the list, by address. All texts: the query is flattened.
#[derive(Deserialize, Default, Clone)]
pub struct Filters {
    q: Option<String>,
    presence: Option<String>,
    risk: Option<String>,
    signal: Option<String>,
    alts: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

impl Filters {
    /// Their names in the address, and what they hold.
    pub fn pairs(&self) -> [(&'static str, &Option<String>); 7] {
        [
            ("q", &self.q),
            ("presence", &self.presence),
            ("risk", &self.risk),
            ("signal", &self.signal),
            ("alts", &self.alts),
            ("sort", &self.sort),
            ("dir", &self.dir),
        ]
    }
}

#[derive(Serialize)]
pub struct Detections {
    total: usize,
    present: usize,
    left: usize,
    query: String,
    presence: &'static str,
    presences: Vec<Segment>,
    risk: &'static str,
    risks: Vec<Segment>,
    signal: &'static str,
    signals: Vec<Segment>,
    alts_only: bool,
    sort: &'static str,
    sorts: Vec<Segment>,
    ascending: bool,
    /// The same list the other way round, and what its button says.
    other_dir: String,
    dir_label: String,
    count: String,
    filtered: bool,
    shown: Vec<Shown>,
}

impl Detections {
    pub fn of(
        mut found: Vec<Detection>,
        asked: &Asked,
        members: &MemberFiles<'_>,
        here: &str,
    ) -> Self {
        let filters = &asked.filters;
        let pick = |asked: &Option<String>, values: &[&'static str]| {
            values
                .iter()
                .copied()
                .find(|value| asked.as_deref() == Some(*value))
                .unwrap_or("all")
        };
        let presence = pick(&filters.presence, &["present", "left"]);
        let risk = pick(&filters.risk, &["high", "medium", "low"]);
        let signal = pick(&filters.signal, &FAMILIES);
        let alts_only = filters.alts.is_some();
        let query = filters.q.clone().unwrap_or_default().trim().to_string();
        let (sort, _, usual) = SORTS
            .iter()
            .copied()
            .find(|(value, ..)| filters.sort.as_deref() == Some(*value))
            .unwrap_or(SORTS[0]);
        let ascending = match filters.dir.as_deref() {
            Some("asc") => true,
            Some("desc") => false,
            _ => usual == "asc",
        };
        let total = found.len();
        let present = found
            .iter()
            .filter(|detection| detection.is_on_server)
            .count();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for detection in &found {
            for family in detection.families() {
                *counts.entry(family).or_default() += 1;
            }
        }
        let needle = query.to_lowercase();
        found.retain(|d| {
            (presence != "present" || d.is_on_server)
                && (presence != "left" || !d.is_on_server)
                && (risk == "all" || d.risk() == risk)
                && (signal == "all" || d.families().contains(&signal))
                && (!alts_only || !d.suspected_alts.is_empty())
                && (needle.is_empty() || {
                    let mut haystack = vec![
                        d.display_name.clone(),
                        d.username.clone(),
                        Some(d.id.clone()),
                    ];
                    for alt in &d.suspected_alts {
                        haystack.push(alt.username.clone());
                        haystack.push(Some(alt.user_id.clone()));
                    }
                    haystack
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                        .contains(&needle)
                })
        });
        sort_by(&mut found, sort, ascending);
        let shown_count = found.len();
        // Open above the list as it is filtered.
        let report = asked.address(here);
        let report = format!(
            "{report}{}report=",
            if report.contains('?') { '&' } else { '?' }
        );
        let filtered =
            !query.is_empty() || presence != "all" || risk != "all" || signal != "all" || alts_only;
        Self {
            total,
            present,
            left: total - present,
            query,
            presence,
            presences: vec![
                choice("all", format!("{} ({total})", text("da_filter_all"))),
                choice("present", format!("{} ({present})", text("da_present"))),
                choice("left", format!("{} ({})", text("da_left"), total - present)),
            ],
            risk,
            risks: ["all", "high", "medium", "low"]
                .into_iter()
                .map(|value| choice(value, text(&format!("da_filter_risk_{value}"))))
                .collect(),
            signal,
            signals: std::iter::once(choice("all", text("da_filter_signal_all")))
                .chain(FAMILIES.iter().filter_map(|family| {
                    counts.get(family).map(|count| {
                        choice(
                            family,
                            format!("{} ({count})", text(&format!("da_signal_family_{family}"))),
                        )
                    })
                }))
                .collect(),
            alts_only,
            sort,
            sorts: SORTS
                .iter()
                .map(|(value, label, _)| choice(value, text(label)))
                .collect(),
            ascending,
            other_dir: {
                let dir = if ascending { "desc" } else { "asc" };
                let other = Asked {
                    filters: Filters {
                        dir: Some(dir.to_string()),
                        ..filters.clone()
                    },
                    ..Asked::default()
                };
                other.address(here)
            },
            dir_label: text(if ascending {
                "da_sort_asc"
            } else {
                "da_sort_desc"
            }),
            count: text_with(
                "da_detection_count",
                &[
                    ("shown", &shown_count.to_string()),
                    ("total", &total.to_string()),
                ],
            ),
            filtered,
            shown: found
                .iter()
                .map(|detection| shown_detection(detection, members, &report))
                .collect(),
        }
    }
}

fn choice(value: &'static str, label: String) -> Segment {
    Segment {
        value,
        label,
        icon: "",
        title: "",
    }
}
