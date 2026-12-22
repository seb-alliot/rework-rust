//! The cell in figures: how many cases come in and close, who carries them.
//! No title, no name of anyone followed, nothing a case holds, so the direction
//! reads it without an emergency access.
use runique::{prelude::*, translation::current_lang};

use super::labels;
use super::saved::{Counted, Customization, Review};
use crate::pages::dashboard::shared::form_choices::Identity;
use crate::pages::dashboard::shared::translated_texts::{number, text, text_with};

/// The categories offered while the cell wrote none.
const USUAL_CATEGORIES: [&str; 4] = ["SOUTIEN", "MEDIATION", "SIGNALEMENT", "SUIVI"];
/// Cases closed before the reasons existed, or from Discord.
const NO_REASON: &str = "UNSPECIFIED";
const MONTHS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// As `pages/dashboard/staff/wellbeing_review.html` takes it.
#[derive(Serialize)]
pub struct CellReview {
    figures: [Figure; 4],
    months: Vec<Month>,
    categories_title: String,
    categories: Vec<Bar>,
    /// The files of notes, once the cell wrote one.
    files: Option<[Figure; 4]>,
    stages: Vec<Bar>,
    tags: Vec<Bar>,
    reasons: Vec<Bar>,
    load: Vec<Carried>,
}

/// As the `stat` component takes it.
#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
    icon: &'static str,
    tone: &'static str,
}

/// The cases opened and closed in a month, each bar in percent of the highest.
#[derive(Serialize)]
struct Month {
    name: String,
    opened: String,
    closed: String,
    opened_height: String,
    closed_height: String,
}

#[derive(Serialize)]
struct Bar {
    label: String,
    value: String,
    /// In percent of the longest bar.
    width: String,
}

/// The active cases a member of the cell follows.
#[derive(Serialize)]
struct Carried {
    name: String,
    counts: String,
    width: String,
    is_overloaded: bool,
}

impl CellReview {
    /// `named`: the members of the cell the bot knows.
    pub fn of(review: &Review, custom: &Customization, named: &HashMap<String, Identity>) -> Self {
        let stats = &review.stats;
        let figure = |label: &str, value: String, icon, tone| Figure {
            label: text(label),
            value,
            icon,
            tone,
        };
        let triage = stats.median_triage_hours.map_or_else(
            || "-".to_string(),
            |hours| text_with("wb_stats_hours", &[("hours", &number(hours))]),
        );
        let highest_month = stats
            .months
            .iter()
            .flat_map(|month| [month.opened, month.closed])
            .max()
            .unwrap_or_default();
        let active_in = |id: &str| {
            let counted = stats.active_by_category.iter().find(|(key, _)| key == id);
            counted.map_or(0, |&(_, count)| count)
        };
        // The cell's categories, then those it removed which still have active cases.
        let mut categories: Vec<&str> = if custom.categories.is_empty() {
            USUAL_CATEGORIES.to_vec()
        } else {
            let own = custom.categories.iter();
            own.map(|category| category.id.as_str()).collect()
        };
        for (id, _) in &stats.active_by_category {
            if !categories.contains(&id.as_str()) {
                categories.push(id);
            }
        }
        let categories: Vec<(String, i64)> = categories
            .into_iter()
            .map(|id| (labels::category(custom, id), active_in(id)))
            .collect();
        let reasons: Vec<(String, i64)> = labels::CLOSE_REASONS
            .into_iter()
            .chain([NO_REASON])
            .filter_map(|code| {
                let count = *stats.closed_by_reason.get(code)?;
                (count > 0).then(|| (labels::close_reason(code), count))
            })
            .collect();
        let most_carried = review.load.iter().map(|entry| entry.active).max();
        let most_carried = most_carried.unwrap_or_default();
        Self {
            figures: [
                figure(
                    "wb_stats_opened_30",
                    number(stats.opened_last30),
                    "plus",
                    "primary",
                ),
                figure(
                    "wb_stats_closed_30",
                    number(stats.closed_last30),
                    "check",
                    "success",
                ),
                figure(
                    "wb_stats_critical_unassigned",
                    number(stats.critical_unassigned),
                    "alert-triangle",
                    "danger",
                ),
                figure("wb_stats_triage", triage, "clock", "warning"),
            ],
            months: stats
                .months
                .iter()
                .map(|month| Month {
                    name: month_name(&month.month),
                    opened: number(month.opened),
                    closed: number(month.closed),
                    opened_height: share(month.opened, highest_month),
                    closed_height: share(month.closed, highest_month),
                })
                .collect(),
            categories_title: text_with(
                "wb_stats_by_category",
                &[("count", &number(stats.active))],
            ),
            categories: bars(categories),
            files: review
                .profiles
                .as_ref()
                .filter(|files| files.notes > 0)
                .map(|files| {
                    [
                        figure(
                            "wb_stats_profiles_people",
                            number(files.people),
                            "users",
                            "primary",
                        ),
                        figure(
                            "wb_stats_profiles_notes",
                            number(files.notes),
                            "sticky-note",
                            "neutral",
                        ),
                        figure(
                            "wb_stats_profiles_sensitive",
                            number(files.sensitive),
                            "eye",
                            "warning",
                        ),
                        figure(
                            "wb_stats_profiles_expiring",
                            number(files.expiring_soon),
                            "clock",
                            "danger",
                        ),
                    ]
                }),
            stages: bars(named_counts(&review.stages)),
            tags: bars(named_counts(&review.tags)),
            reasons: bars(reasons),
            load: review
                .load
                .iter()
                .map(|entry| Carried {
                    name: named.get(&entry.user_id).map_or_else(
                        || entry.user_id.clone(),
                        |member| member.display_name.clone(),
                    ),
                    counts: text_with(
                        "wb_load_counts",
                        &[
                            ("active", &number(entry.active)),
                            ("critical", &number(entry.critical)),
                        ],
                    ),
                    width: share(entry.active, most_carried),
                    is_overloaded: entry.overloaded,
                })
                .collect(),
        }
    }
}

fn named_counts(counted: &[Counted]) -> Vec<(String, i64)> {
    let counted = counted.iter();
    counted
        .map(|entry| (entry.label.clone(), entry.count))
        .collect()
}

fn bars(counted: Vec<(String, i64)>) -> Vec<Bar> {
    let longest = counted.iter().map(|&(_, count)| count).max();
    let longest = longest.unwrap_or_default();
    counted
        .into_iter()
        .map(|(label, count)| Bar {
            label,
            value: number(count),
            width: share(count, longest),
        })
        .collect()
}

/// `count` in percent of `highest`, which counts for one when nothing does.
fn share(count: i64, highest: i64) -> String {
    format!("{:.1}", count as f64 / highest.max(1) as f64 * 100.0)
}

/// `2026-12` as `déc.`; left as it is when it isn't a month.
fn month_name(key: &str) -> String {
    let names = if current_lang().code() == "fr" {
        MONTHS_FR
    } else {
        MONTHS_EN
    };
    let month = key
        .split('-')
        .nth(1)
        .and_then(|month| month.parse::<usize>().ok());
    month
        .and_then(|month| names.get(month.checked_sub(1)?))
        .map_or_else(|| key.to_string(), |name| (*name).to_string())
}
