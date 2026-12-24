//! The form that writes an alert.
use runique::prelude::*;

use super::bot_answers::Rule;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The measures an alert can follow, in the order of the form.
pub(super) const METRICS: [(&str, &str); 10] = [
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

pub(super) const CONDITIONS: [(&str, &str); 4] = [
    ("drop_pct", "anx_alert_c_drop"),
    ("rise_pct", "anx_alert_c_rise"),
    ("above", "anx_alert_c_above"),
    ("below", "anx_alert_c_below"),
];

pub(super) const WINDOWS: [(&str, &str); 3] = [
    ("hour", "anx_alert_w_hour"),
    ("day", "anx_alert_w_day"),
    ("week", "anx_alert_w_week"),
];

/// Ready-made alerts: name, measure, condition, threshold, window.
pub(super) const ALERT_PRESETS: [(&str, &str, &str, f64, &str); 6] = [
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

#[derive(Serialize)]
pub(super) struct AlertPreset {
    pub(super) name: String,
    pub(super) sentence: String,
    pub(super) form: AlertForm,
}

/// A rule as its dialog edits it.
#[derive(Serialize)]
pub(super) struct AlertForm {
    /// The id of its dialog.
    dialog: String,
    title: String,
    /// Where it is saved.
    save_to: String,
    pub(super) name: String,
    pub(super) metric: String,
    pub(super) condition: String,
    pub(super) threshold: String,
    pub(super) window: String,
    pub(super) channel_id: String,
    pub(super) notify_channel_id: String,
    pub(super) notify_user_ids: Vec<String>,
    is_on: bool,
    cooldown_hours: String,
}

pub(super) fn alert_form(dialog: String, title: &str, save_to: String, rule: &Rule) -> AlertForm {
    AlertForm {
        dialog,
        title: text(title),
        save_to,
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
pub(super) fn blank_rule() -> Rule {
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
