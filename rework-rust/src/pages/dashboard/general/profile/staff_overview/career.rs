//! The grades, the warnings and the absences.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    dates::day_or_dash,
    saved::{Absence, GradeEvent, Warning},
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct Career {
    pub(super) staff_for: String,
    pub(super) staff_since: String,
    pub(super) grade_for: String,
    pub(super) grade_since: String,
    pub(super) is_tutor: bool,
    pub(super) line_id: String,
}

#[derive(Serialize)]
pub(super) struct GradeLine {
    details: String,
    said: String,
}

#[derive(Serialize)]
pub(super) struct WarningLine {
    is_active: bool,
    date: String,
    pub(super) reason: String,
    expires: Option<String>,
}

#[derive(Serialize)]
pub(super) struct AbsenceLine {
    pub(super) kind: String,
    pub(super) status: String,
    tone: &'static str,
    pub(super) reason: String,
    said: String,
}

pub(super) fn grade_line(event: &GradeEvent, zone: &Tz) -> GradeLine {
    let by = text_with(
        "pf_by_user_cap",
        &[("user", event.user.as_deref().unwrap_or_default())],
    );
    GradeLine {
        details: event.details.clone().unwrap_or_default(),
        said: format!("{} · {by}", day_or_dash(event.date_iso.as_ref(), zone)),
    }
}

pub(super) fn warning_line(warning: &Warning, zone: &Tz) -> WarningLine {
    WarningLine {
        is_active: warning.is_active,
        date: day_or_dash(warning.created_at.as_ref(), zone),
        reason: warning.reason.clone().unwrap_or_default(),
        expires: warning
            .expires_at
            .as_ref()
            .map(|date| text_with("pf_expires_on", &[("date", &day_or_dash(Some(date), zone))])),
    }
}

pub(super) fn absence_line(absence: &Absence, zone: &Tz) -> AbsenceLine {
    let until = if absence.is_indefinite {
        text("pf_indefinite")
    } else {
        day_or_dash(absence.end_date.as_ref(), zone)
    };
    AbsenceLine {
        kind: absence.kind.clone(),
        status: absence.status.clone(),
        tone: match absence.status.as_str() {
            "APPROVED" => "success",
            "PENDING" => "warning",
            _ => "neutral",
        },
        reason: absence.reason.clone().unwrap_or_default(),
        said: text_with(
            "pf_from_to",
            &[
                ("from", &day_or_dash(absence.start_date.as_ref(), zone)),
                ("to", &until),
            ],
        ),
    }
}
