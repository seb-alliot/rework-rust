//! The testing period and its reports.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    dates::day_or_dash,
    saved::{MentorReport, TestingPeriod, filled},
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct PeriodCard {
    goal: String,
    pub(super) status: String,
    tone: &'static str,
    started: String,
    mentor: Option<String>,
    reports: Vec<ReportLine>,
}

#[derive(Serialize)]
struct ReportLine {
    kind: String,
    tone: &'static str,
    date: String,
    content: String,
}

pub(super) fn period_card(period: &TestingPeriod, zone: &Tz) -> PeriodCard {
    let (tone, status) = match period.status.as_str() {
        "PASSED" => ("success", "pf_passed"),
        "ONGOING" => ("warning", "home_in_progress"),
        _ => ("danger", "pf_failed"),
    };
    let mentor = period.mentor.as_ref();
    PeriodCard {
        goal: filled(&period.target_grade).map_or_else(|| text("pf_staff_grade"), str::to_string),
        status: text(status),
        tone,
        started: text_with(
            "pf_start_date",
            &[("date", &day_or_dash(period.start_date.as_ref(), zone))],
        ),
        mentor: mentor
            .and_then(|mentor| filled(&mentor.username))
            .map(str::to_string),
        reports: period
            .reports
            .iter()
            .map(|report| report_line(report, zone))
            .collect(),
    }
}

fn report_line(report: &MentorReport, zone: &Tz) -> ReportLine {
    ReportLine {
        kind: report.kind.clone(),
        tone: match report.kind.as_str() {
            "POSITIVE" => "success",
            "NEGATIVE" => "danger",
            _ => "neutral",
        },
        date: day_or_dash(report.created_at.as_ref(), zone),
        content: report.content.clone().unwrap_or_default(),
    }
}
