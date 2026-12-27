//! The cell in figures: how many cases come in and close, who carries them.
//! No title, no name of anyone followed, nothing a case holds, so the direction
//! reads it without an emergency access.
use runique::{prelude::*, translation::current_lang};
use std::{borrow::Cow, collections::HashSet};

use super::saved::{CaseFigures, Counted, Customization, FileFigures, ReferentLoad, Review};
use crate::cases::labels;
use named_members::Identity;
use tools::{
    figures::tiles::Stat,
    writing::translated_texts::{number, text, text_with},
};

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
pub struct CellReview<'a> {
    figures: [Stat; 4],
    months: Vec<Month<'a>>,
    categories_title: String,
    categories: Vec<Bar<'a>>,
    /// The files of notes, once the cell wrote one.
    files: Option<[Stat; 4]>,
    stages: Vec<Bar<'a>>,
    tags: Vec<Bar<'a>>,
    reasons: Vec<Bar<'a>>,
    load: Vec<Carried<'a>>,
}

/// The cases opened and closed in a month, each bar in percent of the highest.
#[derive(Serialize)]
struct Month<'a> {
    name: &'a str,
    opened: String,
    closed: String,
    opened_height: String,
    closed_height: String,
}

#[derive(Serialize)]
struct Bar<'a> {
    label: Cow<'a, str>,
    value: String,
    /// In percent of the longest bar.
    width: String,
}

/// The active cases a member of the cell follows.
#[derive(Serialize)]
struct Carried<'a> {
    name: &'a str,
    counts: String,
    width: String,
    is_overloaded: bool,
}

fn figure(label: &str, value: String, icon: &'static str, tone: &'static str) -> Stat {
    Stat {
        label: text(label),
        value,
        icon,
        tone,
    }
}

impl<'a> CellReview<'a> {
    /// `named`: the members of the cell the bot knows.
    pub fn of(
        review: &'a Review,
        custom: &'a Customization,
        named: &'a HashMap<String, Identity>,
    ) -> Self {
        let stats = &review.stats;
        let files = review.profiles.as_ref();
        Self {
            figures: figures(stats),
            months: months(stats),
            categories_title: text_with(
                "wb_stats_by_category",
                &[("count", &number(stats.active))],
            ),
            categories: bars(categories(stats, custom)),
            files: files.filter(|files| files.notes > 0).map(figures_of_files),
            stages: bars(named_counts(&review.stages)),
            tags: bars(named_counts(&review.tags)),
            reasons: bars(reasons(stats)),
            load: carried(&review.load, named),
        }
    }
}

fn figures(stats: &CaseFigures) -> [Stat; 4] {
    let triage = stats.median_triage_hours.map_or_else(
        || "-".to_string(),
        |hours| text_with("wb_stats_hours", &[("hours", &number(hours))]),
    );
    [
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
    ]
}

fn figures_of_files(files: &FileFigures) -> [Stat; 4] {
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
}

fn months(stats: &CaseFigures) -> Vec<Month<'_>> {
    let months = stats.months.iter();
    let highest = months.flat_map(|month| [month.opened, month.closed]).max();
    let highest = highest.unwrap_or_default();
    let names = if current_lang().code() == "fr" {
        MONTHS_FR
    } else {
        MONTHS_EN
    };
    let months = stats.months.iter().map(|month| Month {
        name: month_name(&month.month, &names),
        opened: number(month.opened),
        closed: number(month.closed),
        opened_height: share(month.opened, highest),
        closed_height: share(month.closed, highest),
    });
    months.collect()
}

/// The cell's categories, then those it removed which still have active cases.
fn categories<'a>(stats: &CaseFigures, custom: &'a Customization) -> Vec<(Cow<'a, str>, i64)> {
    let counted = &stats.active_by_category;
    let offered: Vec<&str> = if custom.categories.is_empty() {
        USUAL_CATEGORIES.to_vec()
    } else {
        let own = custom.categories.iter();
        own.map(|category| category.id.as_str()).collect()
    };
    let mut listed: HashSet<&str> = offered.iter().copied().collect();
    let removed = counted.iter().map(|(id, _)| id.as_str());
    let removed: Vec<&str> = removed.filter(|id| listed.insert(id)).collect();
    let active_in = |id: &str| {
        let counted = counted.iter().find(|(key, _)| key == id);
        counted.map_or(0, |&(_, count)| count)
    };
    offered
        .into_iter()
        .chain(removed)
        .map(|id| (labels::category(custom, id), active_in(id)))
        .collect()
}

fn reasons(stats: &CaseFigures) -> Vec<(Cow<'static, str>, i64)> {
    labels::CLOSE_REASONS
        .into_iter()
        .chain([NO_REASON])
        .filter_map(|code| {
            let count = *stats.closed_by_reason.get(code)?;
            (count > 0).then(|| (labels::close_reason(code).into(), count))
        })
        .collect()
}

fn carried<'a>(load: &'a [ReferentLoad], named: &'a HashMap<String, Identity>) -> Vec<Carried<'a>> {
    let most = load.iter().map(|entry| entry.active).max();
    let most = most.unwrap_or_default();
    let load = load.iter().map(|entry| Carried {
        name: named
            .get(&entry.user_id)
            .map_or(&entry.user_id, |member| &member.display_name),
        counts: text_with(
            "wb_load_counts",
            &[
                ("active", &number(entry.active)),
                ("critical", &number(entry.critical)),
            ],
        ),
        width: share(entry.active, most),
        is_overloaded: entry.overloaded,
    });
    load.collect()
}

fn named_counts(counted: &[Counted]) -> Vec<(Cow<'_, str>, i64)> {
    let counted = counted.iter();
    counted
        .map(|entry| (Cow::Borrowed(entry.label.as_str()), entry.count))
        .collect()
}

fn bars(counted: Vec<(Cow<'_, str>, i64)>) -> Vec<Bar<'_>> {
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
fn month_name<'a>(key: &'a str, names: &[&'static str; 12]) -> &'a str {
    let month = key
        .split('-')
        .nth(1)
        .and_then(|month| month.parse::<usize>().ok());
    month
        .and_then(|month| names.get(month.checked_sub(1)?).copied())
        .unwrap_or(key)
}
