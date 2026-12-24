//! The staff file of the member: their career, what was held against them and
//! what their managers wrote. The bot already emptied what the reader's role
//! doesn't open.
mod career;
mod notes;
mod testing_period;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    dates::{day_or_dash, time_since},
    figures::Figure,
    saved::{Resignation, StaffAnswer},
};
use career::{AbsenceLine, Career, GradeLine, WarningLine, absence_line, grade_line, warning_line};
use notes::{NOTE_KINDS, NoteKind, Notes, note_line};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};
use testing_period::{PeriodCard, period_card};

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
    /// The one holding the staff: the main one of a network.
    server: String,
}

#[derive(Serialize)]
struct Restriction {
    reason: String,
    until: String,
}

#[derive(Serialize)]
struct Heading {
    kind: String,
    title: String,
}

#[derive(Serialize)]
struct Resigning {
    pending: Option<Pending>,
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
        Self {
            figures,
            restriction: answer.is_blacklisted.then(|| Restriction {
                reason: answer.blacklist_reason.clone().unwrap_or_default(),
                until: answer.blacklist_end_date.as_ref().map_or_else(
                    || text("pf_permanent_restriction"),
                    |end| {
                        text_with(
                            "pf_restriction_end",
                            &[("date", &day_or_dash(Some(end), zone))],
                        )
                    },
                ),
            }),
            career: Career {
                staff_for: time_since(staff.joined_staff_at.as_ref(), zone),
                staff_since: day_or_dash(staff.joined_staff_at.as_ref(), zone),
                grade_for: time_since(staff.current_role_started_at.as_ref(), zone),
                grade_since: day_or_dash(staff.current_role_started_at.as_ref(), zone),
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
                    .map(|note| note_line(note, zone))
                    .collect(),
                kinds: NOTE_KINDS
                    .iter()
                    .map(|&(value, label)| NoteKind {
                        value,
                        label: text(label),
                    })
                    .collect(),
                about: staff.user_id.clone(),
            }),
            resignation: resignations.map(|resignations| Resigning {
                pending: resignations
                    .iter()
                    .find(|one| one.staff_user_id == staff.id && one.status == "PENDING")
                    .map(|one| Pending {
                        reason: one.reason.clone().unwrap_or_default(),
                        said: text_with(
                            "pf_submitted_on",
                            &[("date", &day_or_dash(one.created_at.as_ref(), zone))],
                        ),
                    }),
            }),
            server: staff.guild_id.clone(),
        }
    }
}
