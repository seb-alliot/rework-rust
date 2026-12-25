//! A tutoring in a list: who, where it is and what comes next.
use chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
use crate::answer::{Person, Progress, Status, Summary};
use dashboard_frame::visit::member_visit::Visit;
use tools::writing::clock::short_day;
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// A tutoring at a glance, as `TutoringCard.svelte`.
#[derive(Serialize)]
pub struct Card {
    href: String,
    pub(super) name: String,
    avatar_url: Option<String>,
    initial: String,
    /// The grade aimed at, and the tutor.
    about: String,
    /// `None` while it goes on.
    pub(super) status: Option<Badge>,
    pub(super) objectives: String,
    /// The day it is at, or when it ended.
    when: String,
    percent: i64,
    next: String,
    is_overdue: bool,
    is_ongoing: bool,
    /// What the search reads.
    words: String,
}

#[derive(Serialize)]
pub struct Badge {
    pub(super) label: String,
    pub(super) tone: &'static str,
}

impl Card {
    pub(super) fn of(visit: &Visit, summary: &Summary, zone: &Tz, shows_mentor: bool) -> Self {
        let name = summary.apprentice.name();
        let target = summary
            .target_grade
            .as_deref()
            .filter(|grade| !grade.is_empty());
        let mut about = match target {
            Some(grade) => text_with("tu_card_target", &[("grade", grade)]),
            None => text("tu_card_no_target"),
        };
        if shows_mentor {
            about = format!("{about} · {}", mentor_text(summary.mentor.as_ref()));
        }
        let words = [
            name.clone(),
            summary
                .mentor
                .as_ref()
                .map(Person::name)
                .unwrap_or_default(),
            target.unwrap_or_default().to_string(),
        ]
        .join(" ")
        .to_lowercase();
        Self {
            href: format!("{}/{}", link_to(visit.guild_id(), PATH), summary.id),
            initial: initial(&name),
            avatar_url: summary.apprentice.avatar_url.clone(),
            name,
            about,
            status: (summary.status != Status::Ongoing).then(|| status_badge(summary.status)),
            objectives: objectives_text(summary),
            when: when_text(summary, zone),
            percent: percent(summary),
            next: next_report(summary),
            is_overdue: summary.report_overdue,
            is_ongoing: summary.status == Status::Ongoing,
            words,
        }
    }
}

pub(super) fn mentor_text(mentor: Option<&Person>) -> String {
    mentor.map_or_else(
        || text("tu_no_mentor"),
        |mentor| text_with("tu_card_mentor", &[("name", &mentor.name())]),
    )
}

pub(super) fn status_badge(status: Status) -> Badge {
    let (label, tone) = match status {
        Status::Ongoing => ("tu_status_ongoing", "primary"),
        Status::Passed => ("tu_status_passed", "success"),
        Status::Failed => ("tu_status_failed", "danger"),
    };
    Badge {
        label: text(label),
        tone,
    }
}

fn objectives_text(summary: &Summary) -> String {
    text_with(
        "tu_card_objectives",
        &[
            ("acquired", &summary.progress.acquired.to_string()),
            ("total", &summary.progress.total.to_string()),
        ],
    )
}

fn when_text(summary: &Summary, zone: &Tz) -> String {
    if summary.status == Status::Ongoing {
        return text_with(
            "tu_card_day",
            &[
                ("day", &summary.days_elapsed.to_string()),
                ("planned", &summary.planned_duration_days.to_string()),
            ],
        );
    }
    summary.end_date.as_ref().map_or_else(String::new, |end| {
        text_with("tu_card_ended", &[("date", &day_of(end, zone))])
    })
}

/// `21 déc.`, as `formatDay`.
pub(super) fn day_of(at: &DateTime<Utc>, zone: &Tz) -> String {
    short_day(at.with_timezone(zone).date_naive())
}

/// The objectives acquired, from 0 to 100.
fn percent(summary: &Summary) -> i64 {
    let Progress { total, acquired } = summary.progress;
    if total == 0 {
        0
    } else {
        (acquired as f64 / total as f64 * 100.0).round() as i64
    }
}

/// Where the next report is, in a sentence: `nextReportText`.
fn next_report(summary: &Summary) -> String {
    if summary.status != Status::Ongoing {
        return String::new();
    }
    if summary.mentor.is_none() {
        return text("tu_no_mentor");
    }
    let Some(next) = summary.next_report_at else {
        return String::new();
    };
    let seconds = (next - Utc::now()).num_seconds() as f64;
    let days = (seconds / 86_400.0).ceil() as i64;
    if summary.report_overdue {
        text_with("tu_report_overdue", &[("days", &days.abs().to_string())])
    } else if days <= 0 {
        text("tu_report_today")
    } else {
        text_with("tu_report_in", &[("days", &days.to_string())])
    }
}

fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}
