//! Automations: the alerts on a threshold, « tell me when the messages drop
//! by 30 % », each read as a sentence, with the times they rang; and the
//! scheduled reports, a weekly or monthly summary sent in a channel or in
//! private. Each rule and each report is edited in its own dialog, whose form
//! says what it writes.
use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    chart_card::written_number,
    dates::{instant, written_moment},
    filters::{Choice, Options},
    overview::Ask,
};
use crate::guild::analytics;
use crate::guild::analytics::report_schedules;
use crate::guild::staff;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// The measures an alert can follow, in the order of the form.
const METRICS: [(&str, &str); 10] = [
    ("messages", "anx_metric_messages"),
    ("activeMembers", "anx_alert_m_active"),
    ("voiceMinutes", "anx_alert_m_voice"),
    ("joins", "anx_live_joins"),
    ("leaves", "anx_growth_left"),
    ("netJoins", "anx_metric_net_joins"),
    ("sanctions", "anx_fact_sanctions"),
    ("unansweredRate", "anx_resp_unanswered"),
    ("pulseScore", "pulse_alert_metric"),
    ("channelRate", "anx_alert_m_channel_rate"),
];
const CONDITIONS: [(&str, &str); 4] = [
    ("drop_pct", "anx_alert_c_drop"),
    ("rise_pct", "anx_alert_c_rise"),
    ("above", "anx_alert_c_above"),
    ("below", "anx_alert_c_below"),
];
const WINDOWS: [(&str, &str); 3] = [
    ("hour", "anx_alert_w_hour"),
    ("day", "anx_alert_w_day"),
    ("week", "anx_alert_w_week"),
];
/// Ready-made alerts: name, measure, condition, threshold, window.
const ALERT_PRESETS: [(&str, &str, &str, f64, &str); 6] = [
    ("anx_alert_p_drop", "messages", "drop_pct", 30.0, "week"),
    ("anx_alert_p_joins", "joins", "above", 20.0, "hour"),
    ("anx_alert_p_leaves", "leaves", "above", 10.0, "day"),
    ("anx_alert_p_sanctions", "sanctions", "above", 10.0, "day"),
    (
        "anx_alert_p_unanswered",
        "unansweredRate",
        "above",
        30.0,
        "week",
    ),
    (
        "anx_alert_p_voice",
        "voiceMinutes",
        "drop_pct",
        40.0,
        "week",
    ),
];
/// What a report can hold, in the order of the form.
const SECTIONS: [(&str, &str); 7] = [
    ("kotbo_work", "anx_rep_s_kotbo_work"),
    ("overview", "anx_rep_s_overview"),
    ("top_members", "anx_top_members_messages"),
    ("top_channels", "anx_top_channels_messages"),
    ("anomalies", "anx_rep_s_anomalies"),
    ("moderation", "anx_fact_sanctions"),
    ("responses", "anx_tab_responses"),
];
/// The days of a weekly report, numbered from Sunday.
const WEEKDAYS: [&str; 7] = [
    "anx_rep_day_0",
    "anx_rep_day_1",
    "anx_rep_day_2",
    "anx_rep_day_3",
    "anx_rep_day_4",
    "anx_rep_day_5",
    "anx_rep_day_6",
];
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
/// The sections a new report starts with.
const USUAL_SECTIONS: [&str; 5] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
];

/// `/analytics/alerts`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AlertsAnswer {
    rules: Vec<Rule>,
    events: Vec<Event>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Rule {
    id: String,
    name: String,
    metric: String,
    condition: String,
    threshold: f64,
    window: String,
    channel_id: Option<String>,
    notify_channel_id: Option<String>,
    notify_user_ids: Vec<String>,
    enabled: bool,
    cooldown_hours: f64,
    last_triggered_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Event {
    rule_id: String,
    value: f64,
    baseline: Option<f64>,
    delivered: bool,
    triggered_at: String,
}

/// `/analytics/reports`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ReportsAnswer {
    schedules: Vec<Schedule>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Schedule {
    id: String,
    frequency: String,
    weekday: i64,
    month_day: i64,
    hour: i64,
    channel_id: Option<String>,
    user_ids: Vec<String>,
    sections: Vec<String>,
    enabled: bool,
    next_run_at: Option<String>,
}

/// A choice of a plain select.
#[derive(Serialize)]
struct Named {
    id: String,
    label: String,
}

/// Who can be told, shared by every form of the page.
#[derive(Serialize)]
struct Recipients {
    channels: Vec<Choice>,
    staff: Vec<Choice>,
}

/// What `analytics_alerts` of `components/analytics/automation.html` shows.
#[derive(Serialize)]
pub struct Alerts {
    may_edit: bool,
    rules: Vec<RuleShown>,
    presets: Vec<AlertPreset>,
    events: Vec<EventShown>,
    /// The form of a new rule.
    blank: AlertForm,
    recipients: Recipients,
    metrics: Vec<Named>,
    conditions: Vec<Named>,
    windows: Vec<Named>,
}

#[derive(Serialize)]
struct RuleShown {
    name: String,
    sentence: String,
    meta: String,
    is_on: bool,
    /// `PUT …`, what its switch sends beside `enabled`, and `DELETE …`.
    writes: String,
    toggled: String,
    removes: String,
    form: AlertForm,
}

#[derive(Serialize)]
struct AlertPreset {
    name: String,
    sentence: String,
    form: AlertForm,
}

/// A rule as its dialog edits it.
#[derive(Serialize)]
struct AlertForm {
    /// The id of its dialog.
    dialog: String,
    title: String,
    writes: String,
    name: String,
    metric: String,
    condition: String,
    threshold: String,
    window: String,
    channel_id: String,
    notify_channel_id: String,
    notify_user_ids: Vec<String>,
    is_on: bool,
    cooldown_hours: String,
}

#[derive(Serialize)]
struct EventShown {
    when: String,
    name: String,
    value: String,
    baseline: Option<String>,
    is_undelivered: bool,
}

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
    sections: Vec<Named>,
}

#[derive(Serialize)]
struct ScheduleShown {
    name: String,
    sections: String,
    meta: String,
    is_on: bool,
    writes: String,
    toggled: String,
    removes: String,
    tests: String,
    form: ReportForm,
}

#[derive(Serialize)]
struct ReportPreset {
    name: String,
    sections: String,
    form: ReportForm,
}

#[derive(Serialize)]
struct ReportForm {
    dialog: String,
    title: String,
    writes: String,
    frequency: String,
    weekday: String,
    month_day: String,
    hour: String,
    channel_id: String,
    user_ids: Vec<String>,
    sections: Vec<String>,
    is_on: bool,
}

fn named(pairs: &[(&str, &str)]) -> Vec<Named> {
    pairs
        .iter()
        .map(|(id, label)| Named {
            id: String::from(*id),
            label: text(label),
        })
        .collect()
}

fn label_of(pairs: &[(&str, &str)], id: &str) -> String {
    pairs
        .iter()
        .find(|(known, _)| *known == id)
        .map_or_else(|| id.to_string(), |(_, label)| text(label))
}

/// The channels and the staff a message can go to.
async fn recipients(ask: &Ask<'_>, options: &Options) -> Recipients {
    let staff = read_answer::<Value>(staff::members::read(
        ask.visit.engine(),
        ask.visit.member.clone(),
    ))
    .await
    .unwrap_or_default();
    let listed = staff
        .as_array()
        .or_else(|| staff.get("members").and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    let said = |member: &Value, key: &str| {
        member
            .get(key)
            .and_then(Value::as_str)
            .filter(|said| !said.is_empty())
            .map(str::to_string)
    };
    Recipients {
        channels: options.text_channels(),
        staff: listed
            .iter()
            .filter_map(|member| {
                let id = said(member, "userId").or_else(|| said(member, "id"))?;
                let is_member =
                    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
                is_member.then(|| Choice {
                    name: said(member, "displayName")
                        .or_else(|| said(member, "username"))
                        .or_else(|| said(member, "userTag"))
                        .unwrap_or_else(|| id.clone()),
                    id,
                    color: None,
                })
            })
            .collect(),
    }
}

/// `#name · category`, or `#id` for a channel the bot no longer lists.
fn channel_name(channels: &[Choice], id: &str) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(|| format!("#{id}"), |channel| channel.name.clone())
}

/// A rule read as a sentence: « if the messages drop by 30 %, over a week ».
fn sentence(rule: &Rule, channels: &[Choice]) -> String {
    let is_relative = rule.condition == "drop_pct" || rule.condition == "rise_pct";
    let unit = if is_relative || rule.metric == "unansweredRate" {
        " %"
    } else {
        ""
    };
    let place = rule
        .channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .map(|id| {
            format!(
                " {}",
                text_with("anx_alert_in", &[("channel", &channel_name(channels, id))])
            )
        })
        .unwrap_or_default();
    text_with(
        "anx_alert_sentence",
        &[
            ("metric", &label_of(&METRICS, &rule.metric).to_lowercase()),
            ("where", &place),
            (
                "condition",
                &label_of(&CONDITIONS, &rule.condition).to_lowercase(),
            ),
            (
                "threshold",
                &format!("{}{unit}", written_number(rule.threshold)),
            ),
            ("window", &label_of(&WINDOWS, &rule.window).to_lowercase()),
        ],
    )
}

/// Who is told, then what follows: `#alerts · 2 in private · …`.
fn told(channels: &[Choice], channel: Option<&str>, members: usize, then: String) -> String {
    let mut parts = Vec::new();
    if let Some(channel) = channel.filter(|id| !id.is_empty()) {
        parts.push(channel_name(channels, channel));
    }
    if members > 0 {
        parts.push(text_with(
            "anx_alert_dm_count",
            &[("count", &members.to_string())],
        ));
    }
    let who = parts.join(" · ");
    format!("{who} · {then}").trim().to_string()
}

fn alert_form(dialog: String, title: &str, writes: String, rule: &Rule) -> AlertForm {
    AlertForm {
        dialog,
        title: text(title),
        writes,
        name: rule.name.clone(),
        metric: rule.metric.clone(),
        condition: rule.condition.clone(),
        threshold: rule.threshold.to_string(),
        window: rule.window.clone(),
        channel_id: rule.channel_id.clone().unwrap_or_default(),
        notify_channel_id: rule.notify_channel_id.clone().unwrap_or_default(),
        notify_user_ids: rule.notify_user_ids.clone(),
        is_on: rule.enabled,
        cooldown_hours: rule.cooldown_hours.to_string(),
    }
}

/// A rule nobody wrote yet.
fn blank_rule() -> Rule {
    Rule {
        metric: "messages".to_string(),
        condition: "drop_pct".to_string(),
        threshold: 30.0,
        window: "day".to_string(),
        enabled: true,
        cooldown_hours: 24.0,
        ..Rule::default()
    }
}

/// The alerts. `None` when the bot didn't answer.
pub async fn alerts(ask: &Ask<'_>, options: &Options) -> Option<Alerts> {
    let (answer, recipients) = tokio::join!(
        read_answer::<AlertsAnswer>(analytics::alerts::read(
            ask.visit.engine(),
            ask.visit.member.clone()
        )),
        recipients(ask, options),
    );
    let answer = answer?;
    let address = format!("{}/analytics/alerts", ask.api);
    let channels = &recipients.channels;
    let rules: Vec<RuleShown> = answer
        .rules
        .iter()
        .map(|rule| {
            let writes = format!("PUT {address}/{}", urlencoding::encode(&rule.id));
            let last = rule
                .last_triggered_at
                .as_deref()
                .and_then(instant)
                .map_or_else(
                    || text("anx_alert_never"),
                    |at| {
                        text_with(
                            "anx_alert_last",
                            &[("when", &written_moment(&at, ask.zone))],
                        )
                    },
                );
            RuleShown {
                name: rule.name.clone(),
                sentence: sentence(rule, channels),
                meta: told(
                    channels,
                    rule.notify_channel_id.as_deref(),
                    rule.notify_user_ids.len(),
                    last,
                ),
                is_on: rule.enabled,
                toggled: json!({
                    "name": rule.name,
                    "metric": rule.metric,
                    "condition": rule.condition,
                    "threshold": rule.threshold,
                    "window": rule.window,
                    "channelId": rule.channel_id,
                    "notifyChannelId": rule.notify_channel_id,
                    "notifyUserIds": rule.notify_user_ids,
                    "cooldownHours": rule.cooldown_hours,
                })
                .to_string(),
                removes: format!("DELETE {address}/{}", urlencoding::encode(&rule.id)),
                form: alert_form(
                    format!("alert-edit-{}", rule.id),
                    "anx_alert_edit",
                    writes.clone(),
                    rule,
                ),
                writes,
            }
        })
        .collect();
    // A preset a rule already covers, same measure and condition, isn't offered.
    let presets = ALERT_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, (_, metric, condition, _, _))| {
            !answer
                .rules
                .iter()
                .any(|rule| rule.metric == *metric && rule.condition == *condition)
        })
        .map(|(at, (name, metric, condition, threshold, window))| {
            let rule = Rule {
                name: text(name),
                metric: String::from(*metric),
                condition: String::from(*condition),
                threshold: *threshold,
                window: String::from(*window),
                ..blank_rule()
            };
            AlertPreset {
                name: rule.name.clone(),
                sentence: sentence(&rule, channels),
                form: alert_form(
                    format!("alert-preset-{at}"),
                    "anx_alert_new",
                    format!("POST {address}"),
                    &rule,
                ),
            }
        })
        .collect();
    let tenth = |value: f64| written_number((value * 10.0).round() / 10.0);
    Some(Alerts {
        may_edit: ask.visit.member.access.can_manage_settings(),
        presets,
        events: answer
            .events
            .iter()
            .map(|event| EventShown {
                when: instant(&event.triggered_at)
                    .map(|at| written_moment(&at, ask.zone))
                    .unwrap_or_default(),
                name: answer
                    .rules
                    .iter()
                    .find(|rule| rule.id == event.rule_id)
                    .map_or_else(|| text("anx_alert_deleted"), |rule| rule.name.clone()),
                value: tenth(event.value),
                baseline: event.baseline.map(tenth),
                is_undelivered: !event.delivered,
            })
            .collect(),
        rules,
        blank: alert_form(
            "alert-new".to_string(),
            "anx_alert_new",
            format!("POST {address}"),
            &blank_rule(),
        ),
        metrics: named(&METRICS),
        conditions: named(&CONDITIONS),
        windows: named(&WINDOWS),
        recipients,
    })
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

fn report_form(dialog: String, title: &str, writes: String, schedule: &Schedule) -> ReportForm {
    ReportForm {
        dialog,
        title: text(title),
        writes,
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

fn blank_schedule() -> Schedule {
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
    let address = format!("{}/analytics/reports", ask.api);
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
                let one = format!("{address}/{}", urlencoding::encode(&schedule.id));
                let writes = format!("PUT {one}");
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
                    toggled: json!({
                        "frequency": schedule.frequency,
                        "weekday": schedule.weekday,
                        "monthDay": schedule.month_day,
                        "hour": schedule.hour,
                        "channelId": schedule.channel_id,
                        "userIds": schedule.user_ids,
                        "sections": schedule.sections,
                    })
                    .to_string(),
                    removes: format!("DELETE {one}"),
                    tests: format!("POST {one}/test"),
                    form: report_form(
                        format!("report-edit-{}", schedule.id),
                        "anx_rep_edit",
                        writes.clone(),
                        schedule,
                    ),
                    writes,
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
                        format!("POST {address}"),
                        &schedule,
                    ),
                }
            })
            .collect(),
        blank: report_form(
            "report-new".to_string(),
            "anx_rep_new",
            format!("POST {address}"),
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
