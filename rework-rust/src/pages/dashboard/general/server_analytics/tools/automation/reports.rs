//! The scheduled reports.
use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Recipients,
    alerts::told,
    bot_answers::{Named, ReportsAnswer, Schedule},
    label_of, named, recipients,
    report_form::{ReportForm, ReportPreset, SECTIONS, WEEKDAYS, blank_schedule, report_form},
    switched,
};
use crate::{
    drawing::dates::{instant, written_moment},
    overview::Ask,
    tools::filters::Options,
};
use guild_analytics::kept::report_schedules;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

/// The short names of the days, from Monday.
const SHORT_DAYS: [&str; 7] = [
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
    "anx_day_sun",
];

/// What `analytics_reports` shows.
#[derive(Serialize)]
pub struct Reports {
    may_edit: bool,
    schedules: Vec<ScheduleShown>,
    presets: Vec<ReportPreset>,
    blank: ReportForm,
    recipients: Recipients,
    weekdays: Vec<Named>,
    month_days: Vec<String>,
    hours: Vec<Named>,
    pub(super) sections: Vec<Named>,
}

#[derive(Serialize)]
struct ScheduleShown {
    name: String,
    sections: String,
    meta: String,
    is_on: bool,
    /// Where its switch turns it on or off, where it is removed, and tried.
    switches: String,
    removes: String,
    tests: String,
    form: ReportForm,
}

/// When a report goes out: « every Monday at 9 h ».
fn described(schedule: &Schedule) -> String {
    let hour = schedule.hour.to_string();
    if schedule.frequency == "monthly" {
        text_with(
            "anx_rep_monthly_when",
            &[("day", &schedule.month_day.to_string()), ("hour", &hour)],
        )
    } else {
        let day = usize::try_from(schedule.weekday)
            .ok()
            .and_then(|day| WEEKDAYS.get(day))
            .map(|day| text(day))
            .unwrap_or_default();
        text_with("anx_rep_weekly_when", &[("day", &day), ("hour", &hour)])
    }
}

fn section_names(sections: &[String]) -> String {
    sections
        .iter()
        .map(|section| label_of(&SECTIONS, section))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `lun. 21 déc. 09:00`: when the next report goes out.
fn next_run(iso: &str, zone: &Tz) -> String {
    instant(iso)
        .map(|at| {
            let day = at.with_timezone(zone).weekday().num_days_from_monday() as usize;
            format!(
                "{} {}",
                text(SHORT_DAYS[day]).to_lowercase(),
                written_moment(&at, zone)
            )
        })
        .unwrap_or_default()
}

/// The scheduled reports. `None` when the bot didn't answer.
pub async fn reports(ask: &Ask<'_>, options: &Options) -> Option<Reports> {
    let (answer, recipients) = tokio::join!(
        read_answer::<ReportsAnswer>(report_schedules::read(
            ask.visit.engine(),
            ask.visit.member.clone()
        )),
        recipients(ask, options),
    );
    let answer = answer?;
    let address = format!("{}/reports", ask.here);
    let channels = &recipients.channels;
    let all: Vec<String> = SECTIONS.iter().map(|(id, _)| String::from(*id)).collect();
    let pick = |ids: &[&str]| ids.iter().map(|id| String::from(*id)).collect::<Vec<_>>();
    let presets = [
        (
            "anx_rep_p_week",
            "weekly",
            1,
            9,
            pick(&["overview", "top_members", "top_channels", "anomalies"]),
        ),
        ("anx_rep_p_month", "monthly", 1, 9, all),
        (
            "anx_rep_p_moderation",
            "weekly",
            5,
            18,
            pick(&["moderation", "responses", "anomalies"]),
        ),
        (
            "anx_rep_p_kotbo",
            "weekly",
            0,
            18,
            pick(&["kotbo_work", "overview"]),
        ),
    ];
    Some(Reports {
        may_edit: ask.visit.member.access.can_manage_settings(),
        schedules: answer
            .schedules
            .iter()
            .map(|schedule| {
                let id = urlencoding::encode(&schedule.id);
                let kind = text(if schedule.frequency == "monthly" {
                    "anx_rep_monthly"
                } else {
                    "anx_rep_weekly"
                });
                ScheduleShown {
                    name: format!("{kind} · {}", described(schedule)),
                    sections: section_names(&schedule.sections),
                    meta: told(
                        channels,
                        schedule.channel_id.as_deref(),
                        schedule.user_ids.len(),
                        text_with(
                            "anx_rep_next",
                            &[(
                                "when",
                                &next_run(
                                    schedule.next_run_at.as_deref().unwrap_or_default(),
                                    ask.zone,
                                ),
                            )],
                        ),
                    ),
                    is_on: schedule.enabled,
                    switches: format!("{address}/{id}/{}", switched(schedule.enabled)),
                    removes: format!("{address}/{id}/delete"),
                    tests: format!("{address}/{id}/test"),
                    form: report_form(
                        format!("report-edit-{}", schedule.id),
                        "anx_rep_edit",
                        format!("{address}/save/{id}"),
                        schedule,
                    ),
                }
            })
            .collect(),
        presets: presets
            .into_iter()
            .enumerate()
            .map(|(at, (name, frequency, day, hour, sections))| {
                let is_monthly = frequency == "monthly";
                let schedule = Schedule {
                    frequency: frequency.to_string(),
                    weekday: if is_monthly { 1 } else { day },
                    month_day: if is_monthly { day } else { 1 },
                    hour,
                    sections,
                    ..blank_schedule()
                };
                ReportPreset {
                    name: format!("{} · {}", text(name), described(&schedule)),
                    sections: section_names(&schedule.sections),
                    form: report_form(
                        format!("report-preset-{at}"),
                        "anx_rep_new",
                        format!("{address}/save/new"),
                        &schedule,
                    ),
                }
            })
            .collect(),
        blank: report_form(
            "report-new".to_string(),
            "anx_rep_new",
            format!("{address}/save/new"),
            &blank_schedule(),
        ),
        // As the form lists them: Monday first, Sunday last.
        weekdays: [1, 2, 3, 4, 5, 6, 0]
            .into_iter()
            .map(|day: usize| Named {
                id: day.to_string(),
                label: text(WEEKDAYS[day]),
            })
            .collect(),
        month_days: (1..=28).map(|day| day.to_string()).collect(),
        hours: (0..24)
            .map(|hour| Named {
                id: hour.to_string(),
                label: format!("{hour} h"),
            })
            .collect(),
        sections: named(&SECTIONS),
        recipients,
    })
}
