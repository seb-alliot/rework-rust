//! `/analytics/alerts`: "tell me when the activity drops by 30 %". The bot
//! weighs the rules every five minutes; here they are read and written.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{discord_id, discord_ids, enter, enter_to_configure, rounded};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        format::iso_date,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number},
    },
    entities::{
        analytics_alert_event as event,
        analytics_alert_rule::{ActiveModel, Column, Entity, Model},
    },
    guild::access::{InGuild, Own},
};

const MOST_PER_SERVER: u64 = 30;
const LONGEST_NAME: usize = 80;
const MOST_MEMBERS_TOLD: usize = 10;
const HIGHEST_THRESHOLD: f64 = 1_000_000.0;
/// Two weeks.
const LONGEST_SILENCE_HOURS: f64 = 24.0 * 14.0;
const EVENTS_SHOWN: u64 = 50;

const METRICS: [&str; 10] = [
    "messages",
    "voiceMinutes",
    "activeMembers",
    "joins",
    "leaves",
    "netJoins",
    "sanctions",
    "channelRate",
    "unansweredRate",
    "pulseScore",
];
const CONDITIONS: [&str; 4] = ["drop_pct", "rise_pct", "above", "below"];
const WINDOWS: [&str; 3] = ["hour", "day", "week"];
/// What the bot counts hour by hour.
const COUNTED_BY_THE_HOUR: [&str; 6] = [
    "messages",
    "voiceMinutes",
    "activeMembers",
    "joins",
    "leaves",
    "netJoins",
];

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
}

/// A rule as the page sent it, checked.
struct Rule {
    name: String,
    metric: &'static str,
    condition: &'static str,
    threshold: f64,
    window: &'static str,
    channel_id: Option<String>,
    notify_channel_id: Option<String>,
    notify_user_ids: Vec<String>,
    enabled: bool,
    cooldown_hours: i32,
}

/// The one of `known` that was sent.
fn one_of<const N: usize>(known: [&'static str; N], sent: Option<&Value>) -> Option<&'static str> {
    let sent = sent?.as_str()?;
    known.into_iter().find(|one| *one == sent)
}

/// Whether a measure can be weighed over that span: the rhythm of a channel
/// only by the hour, and by the hour only what is counted that often.
fn is_weighed_over(metric: &str, window: &str) -> bool {
    if metric == "channelRate" {
        return window == "hour";
    }
    window != "hour" || COUNTED_BY_THE_HOUR.contains(&metric)
}

/// The hours a rule stays silent after it rang: an hour for a rule by the
/// hour, a day for the others, when none was sent.
fn silence_in(sent: Option<&Value>, window: &str) -> i32 {
    let hours = match sent {
        None | Some(Value::Null) => Some(if window == "hour" { 1.0 } else { 24.0 }),
        sent => number(sent),
    };
    hours.map_or(24, |hours| {
        rounded(hours).clamp(1.0, LONGEST_SILENCE_HOURS) as i32
    })
}

/// The rule in `body`, or the name of the first field that is wrong.
fn rule_in(body: &Value) -> Result<Rule, &'static str> {
    let name = body.get("name").and_then(Value::as_str).unwrap_or_default();
    let name = cut(name.trim(), LONGEST_NAME);
    if name.is_empty() {
        return Err("name");
    }
    let metric = one_of(METRICS, body.get("metric")).ok_or("metric")?;
    let condition = one_of(CONDITIONS, body.get("condition")).ok_or("condition")?;
    let window = one_of(WINDOWS, body.get("window"))
        .filter(|window| is_weighed_over(metric, window))
        .ok_or("window")?;
    let threshold = number(body.get("threshold"))
        .filter(|threshold| (0.0..=HIGHEST_THRESHOLD).contains(threshold))
        .ok_or("threshold")?;
    let channel_id = discord_id(body.get("channelId"));
    if metric == "channelRate" && channel_id.is_none() {
        return Err("channelId");
    }
    let notify_channel_id = discord_id(body.get("notifyChannelId"));
    let notify_user_ids = discord_ids(body.get("notifyUserIds"), MOST_MEMBERS_TOLD);
    if notify_channel_id.is_none() && notify_user_ids.is_empty() {
        return Err("recipients");
    }
    Ok(Rule {
        name: name.to_string(),
        metric,
        condition,
        threshold,
        window,
        channel_id,
        notify_channel_id,
        notify_user_ids,
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
        cooldown_hours: silence_in(body.get("cooldownHours"), window),
    })
}

fn wrong_field(field: &str) -> Failure {
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": t("api.analytics_alert_invalid"), "field": field }),
    )
}

fn not_found() -> Failure {
    let why = t("api.analytics_alert_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

fn shown(rule: &Model) -> Value {
    json!({
        "id": rule.id,
        "guildId": rule.guild_id,
        "name": rule.name,
        "metric": rule.metric,
        "condition": rule.condition,
        "threshold": rule.threshold,
        "window": rule.window,
        "channelId": rule.channel_id,
        "notifyChannelId": rule.notify_channel_id,
        "notifyUserIds": rule.notify_user_ids.as_deref().unwrap_or_default(),
        "enabled": rule.enabled,
        "cooldownHours": rule.cooldown_hours,
        "lastPeriodKey": rule.last_period_key,
        "lastTriggeredAt": rule.last_triggered_at.as_ref().map(iso_date),
        "createdById": rule.created_by_id,
        "createdAt": iso_date(&rule.created_at),
        "updatedAt": iso_date(&rule.updated_at),
    })
}

fn shown_event(event: &event::Model) -> Value {
    json!({
        "id": event.id,
        "guildId": event.guild_id,
        "ruleId": event.rule_id,
        "periodKey": event.period_key,
        "value": event.value,
        "baseline": event.baseline,
        "delivered": event.delivered,
        "triggeredAt": iso_date(&event.triggered_at),
    })
}

/// `GET /analytics/alerts`: the rules, the oldest first, and the last times
/// one of them rang. The free plan reads them too.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let rules = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    let events = event::Entity::find()
        .filter(event::Column::GuildId.eq(guild_id))
        .order_by_desc(event::Column::TriggeredAt)
        .limit(EVENTS_SHOWN)
        .all(db)
        .await?;
    Ok(Json(json!({
        "rules": rules.iter().map(shown).collect::<Vec<_>>(),
        "events": events.iter().map(shown_event).collect::<Vec<_>>(),
    }))
    .into_response())
}

/// `POST /analytics/alerts`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = rule_in(&body).map_err(wrong_field)?;

    let guild_id = member.guild_id.as_str();
    let kept = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .count(db)
        .await?;
    if kept >= MOST_PER_SERVER {
        let why = tf("api.analytics_alert_limit", &[MOST_PER_SERVER]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let rule = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(sent.name),
        metric: Set(sent.metric.to_string()),
        condition: Set(sent.condition.to_string()),
        threshold: Set(sent.threshold),
        window: Set(sent.window.to_string()),
        channel_id: Set(sent.channel_id),
        notify_channel_id: Set(sent.notify_channel_id),
        notify_user_ids: Set(Some(sent.notify_user_ids)),
        enabled: Set(sent.enabled),
        cooldown_hours: Set(sent.cooldown_hours),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(shown(&rule))).into_response())
}

/// `PUT /analytics/alerts/{id}`: a changed rule starts over, its next period
/// is weighed again.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = rule_in(&body).map_err(wrong_field)?;

    let kept = Entity::find_by_id(id.as_str())
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let mut rule: ActiveModel = kept.into();
    rule.name = Set(sent.name);
    rule.metric = Set(sent.metric.to_string());
    rule.condition = Set(sent.condition.to_string());
    rule.threshold = Set(sent.threshold);
    rule.window = Set(sent.window.to_string());
    rule.channel_id = Set(sent.channel_id);
    rule.notify_channel_id = Set(sent.notify_channel_id);
    rule.notify_user_ids = Set(Some(sent.notify_user_ids));
    rule.enabled = Set(sent.enabled);
    rule.cooldown_hours = Set(sent.cooldown_hours);
    rule.last_period_key = Set(None);
    rule.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /analytics/alerts/{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
