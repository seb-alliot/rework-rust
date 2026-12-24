//! The form that plans a report.
use runique::prelude::*;

use super::bot_answers::Schedule;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What a report can hold, in the order of the form.
pub(super) const SECTIONS: [(&str, &str); 7] = [
    ("kotbo_work", "anx_rep_s_kotbo_work"),
    ("overview", "anx_rep_s_overview"),
    ("top_members", "anx_top_members_messages"),
    ("top_channels", "anx_top_channels_messages"),
    ("anomalies", "anx_rep_s_anomalies"),
    ("moderation", "anx_fact_sanctions"),
    ("responses", "anx_tab_responses"),
];

/// The days of a weekly report, numbered from Sunday.
pub(super) const WEEKDAYS: [&str; 7] = [
    "anx_rep_day_0",
    "anx_rep_day_1",
    "anx_rep_day_2",
    "anx_rep_day_3",
    "anx_rep_day_4",
    "anx_rep_day_5",
    "anx_rep_day_6",
];

/// The sections a new report starts with.
const USUAL_SECTIONS: [&str; 5] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
];

#[derive(Serialize)]
pub(super) struct ReportPreset {
    pub(super) name: String,
    pub(super) sections: String,
    pub(super) form: ReportForm,
}

#[derive(Serialize)]
pub(super) struct ReportForm {
    dialog: String,
    title: String,
    /// Where it is saved.
    save_to: String,
    pub(super) frequency: String,
    pub(super) weekday: String,
    pub(super) month_day: String,
    pub(super) hour: String,
    pub(super) channel_id: String,
    pub(super) user_ids: Vec<String>,
    pub(super) sections: Vec<String>,
    is_on: bool,
}

pub(super) fn report_form(
    dialog: String,
    title: &str,
    save_to: String,
    schedule: &Schedule,
) -> ReportForm {
    ReportForm {
        dialog,
        title: text(title),
        save_to,
        frequency: if schedule.frequency == "monthly" {
            "monthly"
        } else {
            "weekly"
        }
        .to_string(),
        weekday: schedule.weekday.to_string(),
        month_day: schedule.month_day.to_string(),
        hour: schedule.hour.to_string(),
        channel_id: schedule.channel_id.clone().unwrap_or_default(),
        user_ids: schedule.user_ids.clone(),
        sections: schedule.sections.clone(),
        is_on: schedule.enabled,
    }
}

pub(super) fn blank_schedule() -> Schedule {
    Schedule {
        frequency: "weekly".to_string(),
        weekday: 1,
        month_day: 1,
        hour: 9,
        sections: USUAL_SECTIONS.iter().map(|id| String::from(*id)).collect(),
        enabled: true,
        ..Schedule::default()
    }
}
