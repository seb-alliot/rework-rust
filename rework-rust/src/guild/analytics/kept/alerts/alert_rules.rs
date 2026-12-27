//! A rule as it is sent, checked and shown.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{
    discord_id, discord_ids,
    formulaires::{AlertRule, Said},
    rounded,
};
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, number},
};
use entities_measures::{analytics_alert_event as event, analytics_alert_rule::Model};

/// A rule as it was sent to the route, checked.
pub(super) struct Rule {
    pub(super) name: String,
    pub(super) metric: String,
    pub(super) condition: String,
    pub(super) threshold: f64,
    pub(super) window: String,
    pub(super) channel_id: Option<String>,
    pub(super) notify_channel_id: Option<String>,
    pub(super) notify_user_ids: Vec<String>,
    pub(super) enabled: bool,
    pub(super) cooldown_hours: i32,
}

/// The hours a rule stays silent after it rang: an hour for a rule by the
/// hour, a day for the others, when none was sent.
fn silence_in(sent: Option<&Value>, window: &str) -> i32 {
    let hours = match sent {
        None | Some(Value::Null) => Some(if window == "hour" { 1.0 } else { 24.0 }),
        sent => number(sent),
    };
    hours.map_or(24, |hours| {
        rounded(hours).clamp(1.0, f64::from(AlertRule::LONGEST_SILENCE_HOURS)) as i32
    })
}

/// The rule in `body`, or the name of the first field that is wrong.
pub(super) fn rule_in(body: &Value) -> Result<Rule, &'static str> {
    let word = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
    let threshold = number(body.get("threshold"));
    let channel_id = discord_id(body.get("channelId"));
    let notify_channel_id = discord_id(body.get("notifyChannelId"));
    let notify_user_ids = discord_ids(body.get("notifyUserIds"), AlertRule::MOST_MEMBERS_TOLD);
    let said = Said {
        name: cut_text(word("name").trim(), AlertRule::LONGEST_NAME),
        metric: word("metric"),
        condition: word("condition"),
        window: word("window"),
        threshold,
        has_channel: channel_id.is_some(),
        has_recipients: notify_channel_id.is_some() || !notify_user_ids.is_empty(),
    };
    if let Some(field) = said.wrong_field() {
        return Err(field);
    }
    Ok(Rule {
        name: said.name.to_string(),
        metric: said.metric.to_string(),
        condition: said.condition.to_string(),
        threshold: threshold.unwrap_or_default(),
        window: said.window.to_string(),
        channel_id,
        notify_channel_id,
        notify_user_ids,
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
        cooldown_hours: silence_in(body.get("cooldownHours"), said.window),
    })
}

pub(super) fn wrong_field(field: &str) -> Failure {
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": t(AlertRule::INVALID), "field": field }),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRule<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub metric: &'a str,
    pub condition: &'a str,
    pub threshold: f64,
    pub window: &'a str,
    pub channel_id: Option<&'a str>,
    pub notify_channel_id: Option<&'a str>,
    pub notify_user_ids: &'a [String],
    pub enabled: bool,
    pub cooldown_hours: i32,
    pub last_period_key: Option<&'a str>,
    pub last_triggered_at: Option<String>,
    pub created_by_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn rule_as_json(rule: &Model) -> ShownRule<'_> {
    ShownRule {
        id: &rule.id,
        guild_id: &rule.guild_id,
        name: &rule.name,
        metric: &rule.metric,
        condition: &rule.condition,
        threshold: rule.threshold,
        window: &rule.window,
        channel_id: rule.channel_id.as_deref(),
        notify_channel_id: rule.notify_channel_id.as_deref(),
        notify_user_ids: rule.notify_user_ids.as_deref().unwrap_or_default(),
        enabled: rule.enabled,
        cooldown_hours: rule.cooldown_hours,
        last_period_key: rule.last_period_key.as_deref(),
        last_triggered_at: rule.last_triggered_at.as_ref().map(iso_date),
        created_by_id: &rule.created_by_id,
        created_at: iso_date(&rule.created_at),
        updated_at: iso_date(&rule.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub rule_id: &'a str,
    pub period_key: &'a str,
    pub value: f64,
    pub baseline: Option<f64>,
    pub delivered: bool,
    pub triggered_at: String,
}

pub(super) fn shown_event(event: &event::Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        rule_id: &event.rule_id,
        period_key: &event.period_key,
        value: event.value,
        baseline: event.baseline,
        delivered: event.delivered,
        triggered_at: iso_date(&event.triggered_at),
    }
}
