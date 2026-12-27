//! The members the bot suspects of a second account: the 200 it answers,
//! filtered and sorted here, and the report of one of them, with the deep
//! analysis the list leaves out.
mod detection;
mod report;
mod shown_list;

use runique::prelude::*;

use super::Asked;
use dashboard_frame::people::shown_members::MemberFiles;
use detection::FAMILIES;
use shown_list::{Shown, shown_detection, sort_by};
use tools::{
    forms::shown_choices::Segment,
    writing::translated_texts::{text, text_with},
};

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
        let picked = Picked::of(filters);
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
        let signals = signals_of(&found);
        found.retain(|detection| picked.keeps(detection));
        sort_by(&mut found, sort, ascending);
        let shown_count = found.len();
        // Open above the list as it is filtered.
        let report = asked.address(here);
        let report = format!(
            "{report}{}report=",
            if report.contains('?') { '&' } else { '?' }
        );
        Self {
            total,
            present,
            left: total - present,
            presence: picked.presence,
            presences: vec![
                choice("all", format!("{} ({total})", text("da_filter_all"))),
                choice("present", format!("{} ({present})", text("da_present"))),
                choice("left", format!("{} ({})", text("da_left"), total - present)),
            ],
            risk: picked.risk,
            risks: ["all", "high", "medium", "low"]
                .into_iter()
                .map(|value| choice(value, text(&format!("da_filter_risk_{value}"))))
                .collect(),
            signal: picked.signal,
            signals,
            alts_only: picked.alts_only,
            sort,
            sorts: SORTS
                .iter()
                .map(|(value, label, _)| choice(value, text(label)))
                .collect(),
            ascending,
            other_dir: turned(filters, ascending, here),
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
            filtered: picked.is_any(),
            query: picked.query,
            shown: found
                .into_iter()
                .map(|detection| shown_detection(detection, members, &report))
                .collect(),
        }
    }
}

/// The filters on, `all` for those that aren't.
struct Picked {
    query: String,
    /// The same, in lower case.
    needle: String,
    presence: &'static str,
    risk: &'static str,
    signal: &'static str,
    alts_only: bool,
}

impl Picked {
    fn of(filters: &Filters) -> Self {
        let pick = |asked: Option<&str>, values: &[&'static str]| {
            let mut values = values.iter().copied();
            values.find(|value| asked == Some(*value)).unwrap_or("all")
        };
        let query = filters.q.as_deref().unwrap_or_default().trim();
        Self {
            needle: query.to_lowercase(),
            query: query.to_string(),
            presence: pick(filters.presence.as_deref(), &["present", "left"]),
            risk: pick(filters.risk.as_deref(), &["high", "medium", "low"]),
            signal: pick(filters.signal.as_deref(), &FAMILIES),
            alts_only: filters.alts.is_some(),
        }
    }

    fn is_any(&self) -> bool {
        !self.query.is_empty()
            || self.presence != "all"
            || self.risk != "all"
            || self.signal != "all"
            || self.alts_only
    }

    fn keeps(&self, detection: &Detection) -> bool {
        (self.presence != "present" || detection.is_on_server)
            && (self.presence != "left" || !detection.is_on_server)
            && (self.risk == "all" || detection.risk() == self.risk)
            && (self.signal == "all" || detection.families().contains(&self.signal))
            && (!self.alts_only || !detection.suspected_alts.is_empty())
            && (self.needle.is_empty() || self.is_named_in(detection))
    }

    /// Searched in the names and the ids, its own and those of its accounts.
    fn is_named_in(&self, detection: &Detection) -> bool {
        let alts = detection.suspected_alts.iter();
        let words: Vec<&str> = [
            detection.display_name.as_deref(),
            detection.username.as_deref(),
            Some(detection.id.as_str()),
        ]
        .into_iter()
        .chain(alts.flat_map(|alt| [alt.username.as_deref(), Some(alt.user_id.as_str())]))
        .flatten()
        .collect();
        words.join(" ").to_lowercase().contains(&self.needle)
    }
}

/// The families of signals found, with how many show each.
fn signals_of(found: &[Detection]) -> Vec<Segment> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for detection in found {
        for family in detection.families() {
            *counts.entry(family).or_default() += 1;
        }
    }
    let families = FAMILIES.iter().filter_map(|family| {
        let count = counts.get(family)?;
        let label = text(&format!("da_signal_family_{family}"));
        Some(choice(family, format!("{label} ({count})")))
    });
    std::iter::once(choice("all", text("da_filter_signal_all")))
        .chain(families)
        .collect()
}

/// The address of the same list, the other way round.
fn turned(filters: &Filters, ascending: bool, here: &str) -> String {
    let dir = if ascending { "desc" } else { "asc" };
    let other = Asked {
        filters: Filters {
            dir: Some(dir.to_string()),
            ..filters.clone()
        },
        ..Asked::default()
    };
    other.address(here)
}

fn choice(value: &'static str, label: String) -> Segment {
    Segment {
        value,
        label,
        icon: "",
        title: "",
    }
}
