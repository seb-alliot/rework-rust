//! The staff file of the member: their career, what was held against them and
//! what their managers wrote. The bot already emptied what the reader's role
//! doesn't open.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    dates::{time_since, written},
    figures::Figure,
    saved::{
        Absence, GradeEvent, MentorReport, Note, Resignation, StaffAnswer, TestingPeriod, Warning,
        filled,
    },
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// The kinds of a manager's note, the first being the usual one.
const NOTE_KINDS: [(&str, &str); 4] = [
    ("NOTE", "pf_report_cat_note"),
    ("PRAISE", "pf_report_cat_praise"),
    ("WARNING", "pf_report_cat_warning"),
    ("FOLLOWUP", "pf_report_cat_followup"),
];

/// What `components/profile/staff_overview.html` shows.
#[derive(Serialize)]
pub struct StaffOverview {
    figures: Vec<Figure>,
    restriction: Option<Restriction>,
    career: Career,
    grade_history: Vec<GradeLine>,
    /// `None` for a block closed to the reader.
    warnings: Option<Vec<WarningLine>>,
    absences: Option<Vec<AbsenceLine>>,
    testing_periods: Vec<PeriodCard>,
    notes: Option<Notes>,
    /// On one's own profile only.
    resignation: Option<Resigning>,
}

#[derive(Serialize)]
struct Restriction {
    reason: String,
    until: String,
}

#[derive(Serialize)]
struct Career {
    staff_for: String,
    staff_since: String,
    grade_for: String,
    grade_since: String,
    is_tutor: bool,
    line_id: String,
}

#[derive(Serialize)]
struct GradeLine {
    details: String,
    said: String,
}

#[derive(Serialize)]
struct WarningLine {
    is_active: bool,
    date: String,
    reason: String,
    expires: Option<String>,
}

#[derive(Serialize)]
struct AbsenceLine {
    kind: String,
    status: String,
    tone: &'static str,
    reason: String,
    said: String,
}

#[derive(Serialize)]
struct PeriodCard {
    goal: String,
    status: String,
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

#[derive(Serialize)]
struct Notes {
    lines: Vec<NoteLine>,
    kinds: Vec<NoteKind>,
    writes: String,
}

#[derive(Serialize)]
struct NoteKind {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct NoteLine {
    /// Its kind and its title, for a note that has one of them.
    heading: Option<Heading>,
    content: String,
    said: String,
    deletes: String,
}

#[derive(Serialize)]
struct Heading {
    kind: String,
    title: String,
}

#[derive(Serialize)]
struct Resigning {
    pending: Option<Pending>,
    writes: String,
}

#[derive(Serialize)]
struct Pending {
    reason: String,
    said: String,
}

impl StaffOverview {
    /// `resignations`: those the reader may see, read on their own profile.
    pub fn of(answer: &StaffAnswer, resignations: Option<&[Resignation]>, zone: &Tz) -> Self {
        let staff = &answer.staff_member;
        let shown = &answer.visibility;
        let api = format!("/api/dashboard/guilds/{}/staff", staff.guild_id);
        let mut figures = vec![
            Figure::new(
                "Messages".to_string(),
                answer.stats.total_messages.to_string(),
                text("pf_total_sent"),
            ),
            Figure::new(
                text("home_opt_voice"),
                format!("{}m", answer.stats.total_voice_minutes.round()),
                text("pf_time_spent"),
            ),
        ];
        if shown.discipline {
            figures.push(Figure::new(
                text("pfx_sanctions"),
                answer.stats.sanctions_issued.to_string(),
                text("pfx_sanctions_note"),
            ));
            figures.push(Figure::new(
                text("pf_warnings_label"),
                answer.stats.active_warnings.to_string(),
                text("pf_active_received"),
            ));
        }
        let notes_api = format!("{api}/{}/notes", staff.user_id);

        Self {
            figures,
            restriction: answer.is_blacklisted.then(|| Restriction {
                reason: answer.blacklist_reason.clone().unwrap_or_default(),
                until: answer.blacklist_end_date.as_ref().map_or_else(
                    || text("pf_permanent_restriction"),
                    |end| text_with("pf_restriction_end", &[("date", &written(Some(end), zone))]),
                ),
            }),
            career: Career {
                staff_for: time_since(staff.joined_staff_at.as_ref(), zone),
                staff_since: written(staff.joined_staff_at.as_ref(), zone),
                grade_for: time_since(staff.current_role_started_at.as_ref(), zone),
                grade_since: written(staff.current_role_started_at.as_ref(), zone),
                is_tutor: staff.is_tutor,
                line_id: staff.id.clone(),
            },
            grade_history: answer
                .grade_history
                .iter()
                .map(|event| grade_line(event, zone))
                .collect(),
            warnings: shown.discipline.then(|| {
                let lines = answer.warnings.iter();
                lines.map(|warning| warning_line(warning, zone)).collect()
            }),
            absences: shown.absences.then(|| {
                let lines = answer.absences.iter();
                lines.map(|absence| absence_line(absence, zone)).collect()
            }),
            testing_periods: answer
                .testing_periods
                .iter()
                .map(|period| period_card(period, zone))
                .collect(),
            notes: shown.manager_notes.then(|| Notes {
                lines: answer
                    .notes_about
                    .iter()
                    .map(|note| note_line(note, &notes_api, zone))
                    .collect(),
                kinds: NOTE_KINDS
                    .iter()
                    .map(|&(value, label)| NoteKind {
                        value,
                        label: text(label),
                    })
                    .collect(),
                writes: format!("POST {notes_api}"),
            }),
            resignation: resignations.map(|resignations| Resigning {
                pending: resignations
                    .iter()
                    .find(|one| one.staff_user_id == staff.id && one.status == "PENDING")
                    .map(|one| Pending {
                        reason: one.reason.clone().unwrap_or_default(),
                        said: text_with(
                            "pf_submitted_on",
                            &[("date", &written(one.created_at.as_ref(), zone))],
                        ),
                    }),
                writes: format!("POST {api}/resignations"),
            }),
        }
    }
}

fn grade_line(event: &GradeEvent, zone: &Tz) -> GradeLine {
    let by = text_with(
        "pf_by_user_cap",
        &[("user", event.user.as_deref().unwrap_or_default())],
    );
    GradeLine {
        details: event.details.clone().unwrap_or_default(),
        said: format!("{} · {by}", written(event.date_iso.as_ref(), zone)),
    }
}

fn warning_line(warning: &Warning, zone: &Tz) -> WarningLine {
    WarningLine {
        is_active: warning.is_active,
        date: written(warning.created_at.as_ref(), zone),
        reason: warning.reason.clone().unwrap_or_default(),
        expires: warning
            .expires_at
            .as_ref()
            .map(|date| text_with("pf_expires_on", &[("date", &written(Some(date), zone))])),
    }
}

fn absence_line(absence: &Absence, zone: &Tz) -> AbsenceLine {
    let until = if absence.is_indefinite {
        text("pf_indefinite")
    } else {
        written(absence.end_date.as_ref(), zone)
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
                ("from", &written(absence.start_date.as_ref(), zone)),
                ("to", &until),
            ],
        ),
    }
}

fn period_card(period: &TestingPeriod, zone: &Tz) -> PeriodCard {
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
            &[("date", &written(period.start_date.as_ref(), zone))],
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
        date: written(report.created_at.as_ref(), zone),
        content: report.content.clone().unwrap_or_default(),
    }
}

fn note_line(note: &Note, api: &str, zone: &Tz) -> NoteLine {
    let kind = note.category.as_deref().unwrap_or("NOTE");
    let title = filled(&note.title);
    let author = note.author.as_ref();
    let author = author
        .and_then(|author| filled(&author.username))
        .map_or_else(|| text("pf_a_manager"), str::to_string);
    NoteLine {
        heading: (kind != "NOTE" || title.is_some()).then(|| Heading {
            kind: NOTE_KINDS
                .iter()
                .find(|(value, _)| *value == kind)
                .map(|(_, label)| text(label))
                .unwrap_or_default(),
            title: title.unwrap_or_default().to_string(),
        }),
        content: note.content.clone().unwrap_or_default(),
        said: text_with(
            "pf_posted_on",
            &[
                ("date", &written(note.created_at.as_ref(), zone)),
                ("author", &author),
            ],
        ),
        deletes: format!("DELETE {api}/{}", note.id),
    }
}
