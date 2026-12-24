//! The alerts on a threshold.
use runique::prelude::*;

use super::{
    Recipients,
    alert_form::{
        ALERT_PRESETS, AlertForm, AlertPreset, CONDITIONS, METRICS, WINDOWS, alert_form, blank_rule,
    },
    bot_answers::{AlertsAnswer, Named, Rule},
    channel_name, label_of, named, recipients, switched,
};
use crate::{
    drawing::{
        chart_card::written_number,
        dates::{instant, written_moment},
    },
    overview::Ask,
    tools::filters::{Choice, Options},
};
use guild_analytics as analytics;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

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
    /// Where its switch turns it on or off, and where it is removed.
    switches: String,
    removes: String,
    form: AlertForm,
}

#[derive(Serialize)]
struct EventShown {
    when: String,
    name: String,
    value: String,
    baseline: Option<String>,
    is_undelivered: bool,
}

/// A rule read as a sentence: « if the messages drop by 30 %, over a week ».
pub(super) fn sentence(rule: &Rule, channels: &[Choice]) -> String {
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
pub(super) fn told(
    channels: &[Choice],
    channel: Option<&str>,
    members: usize,
    then: String,
) -> String {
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

/// The alerts. `None` when the bot didn't answer.
pub async fn alerts(ask: &Ask<'_>, options: &Options) -> Option<Alerts> {
    let (answer, recipients) = tokio::join!(
        read_answer::<AlertsAnswer>(analytics::kept::alerts::read(
            ask.visit.engine(),
            ask.visit.member.clone()
        )),
        recipients(ask, options),
    );
    let answer = answer?;
    let address = format!("{}/alerts", ask.here);
    let channels = &recipients.channels;
    let rules: Vec<RuleShown> = answer
        .rules
        .iter()
        .map(|rule| {
            let id = urlencoding::encode(&rule.id);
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
                switches: format!("{address}/{id}/{}", switched(rule.enabled)),
                removes: format!("{address}/{id}/delete"),
                form: alert_form(
                    format!("alert-edit-{}", rule.id),
                    "anx_alert_edit",
                    format!("{address}/save/{id}"),
                    rule,
                ),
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
                    format!("{address}/save/new"),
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
            format!("{address}/save/new"),
            &blank_rule(),
        ),
        metrics: named(&METRICS),
        conditions: named(&CONDITIONS),
        windows: named(&WINDOWS),
        recipients,
    })
}
