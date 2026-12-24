//! The alerts of a day: how each is said, and where to act on it.
use runique::prelude::Serialize;

use super::level_of;
use crate::answer::Alert;
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{decimal, text},
};

/// The code of an alert, its text and the page where to act.
const ALERTS: &[(&str, &str, Option<&str>)] = &[
    ("insufficient_data", "pulse_alert_insufficient_data", None),
    (
        "activity_critical",
        "pulse_alert_activity_critical",
        Some("/analytics/overview"),
    ),
    (
        "activity_low",
        "pulse_alert_activity_low",
        Some("/analytics/overview"),
    ),
    (
        "moderation_critical",
        "pulse_alert_moderation_critical",
        Some("/security/sanctions"),
    ),
    (
        "toxicity_high",
        "pulse_alert_toxicity_high",
        Some("/security/aegis"),
    ),
    (
        "growth_critical",
        "pulse_alert_growth_critical",
        Some("/analytics/growth"),
    ),
    (
        "growth_stagnant",
        "pulse_alert_growth_stagnant",
        Some("/analytics/growth"),
    ),
    (
        "growth_churn",
        "pulse_alert_growth_churn",
        Some("/analytics/churn"),
    ),
    (
        "engagement_low",
        "pulse_alert_engagement_low",
        Some("/analytics/engagement"),
    ),
    (
        "responses_low",
        "pulse_alert_responses_low",
        Some("/analytics/responses"),
    ),
    (
        "tickets_backlog",
        "pulse_alert_tickets_backlog",
        Some("/tickets"),
    ),
    (
        "channels_unhealthy",
        "pulse_alert_channels_unhealthy",
        Some("/channel-health"),
    ),
    ("excellent", "pulse_alert_excellent", None),
];

/// A `callout`, and where to act.
#[derive(Serialize)]
pub struct Advice {
    pub level: &'static str,
    pub text: String,
    pub href: Option<String>,
}

impl Advice {
    pub fn of(alert: &Alert, guild_id: &str) -> Self {
        let page = known_alert(alert).and_then(|(_, _, page)| *page);
        Self {
            level: level_of(&alert.severity),
            text: alert_text(alert),
            href: page.map(|page| link_to(guild_id, page)),
        }
    }
}

pub fn alert_text(alert: &Alert) -> String {
    let Some((_, name, _)) = known_alert(alert) else {
        return alert.message.clone();
    };
    let params = alert.params.iter().flatten();
    params.fold(text(name), |said, (key, value)| {
        let value = value.as_f64().map_or_else(
            || value.as_str().unwrap_or_default().to_string(),
            |value| decimal(value, 1),
        );
        said.replace(&format!("{{{key}}}"), &value)
    })
}

fn known_alert(
    alert: &Alert,
) -> Option<&'static (&'static str, &'static str, Option<&'static str>)> {
    let code = alert.code.as_deref()?;
    ALERTS.iter().find(|(known, _, _)| *known == code)
}
