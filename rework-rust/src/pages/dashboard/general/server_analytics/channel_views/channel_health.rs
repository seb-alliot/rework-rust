//! Santé des salons texte: a status (dead, declining, saturated, quiet,
//! healthy, growing), a score out of 100 and what to do. The table is
//! filtered by status and sorted by score, the frailest first. It follows the
//! period alone.
use runique::prelude::*;

use super::channels::Asked;
use crate::{
    drawing::chart_card::{relative_delta, written_number, written_ratio},
    overview::Ask,
};
use guild_analytics::channels::channel_health;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::channel_sheet,
    writing::translated_texts::{change_in, duration, percent, text, text_with},
};

const STATUSES: [&str; 6] = [
    "dead",
    "declining",
    "saturated",
    "quiet",
    "healthy",
    "growing",
];

/// What the bot answers to `/analytics/conversation/channel-health`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    channels: Vec<Health>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Health {
    channel_id: String,
    name: String,
    category_name: Option<String>,
    messages: f64,
    prev_messages: f64,
    authors: f64,
    days: f64,
    last_active_days_ago: Option<f64>,
    median_response_sec: Option<f64>,
    unanswered_rate: Option<f64>,
    status: String,
    score: f64,
    suggestion: Option<String>,
}

/// What `components/analytics/channel_health.html` shows.
#[derive(Serialize)]
pub struct ChannelHealth {
    filters: Vec<Filter>,
    rows: Vec<Row>,
}

/// A pill of the statuses, and how many channels have it.
#[derive(Serialize)]
struct Filter {
    label: String,
    count: usize,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Row {
    name: String,
    sheet: Option<String>,
    category: Option<String>,
    status: String,
    /// `error`, `warning` or `success`.
    tone: &'static str,
    score: f64,
    per_day: String,
    change: String,
    authors: String,
    median: String,
    unanswered: String,
    suggestion: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, asked: &Asked) -> Option<ChannelHealth> {
    let address = format!(
        "/analytics/conversation/channel-health?{}",
        ask.settings.period_query()
    );
    let answer = read_answer::<Answer>(async {
        channel_health::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&address)?,
        )
        .await
    })
    .await?;
    let picked = asked
        .status
        .as_deref()
        .filter(|status| STATUSES.contains(status));
    let pill = |status: Option<&str>, label: String, count: usize| Filter {
        label,
        count,
        href: ask
            .settings
            .href("channel-health", &[("status", status.map(str::to_string))]),
        active: picked == status,
    };
    let mut filters = vec![pill(None, text("anx_ch_all"), answer.channels.len())];
    filters.extend(STATUSES.iter().filter_map(|status| {
        let count = answer
            .channels
            .iter()
            .filter(|health| health.status == *status)
            .count();
        (count > 0).then(|| pill(Some(*status), status_label(status), count))
    }));
    Some(ChannelHealth {
        filters,
        rows: answer
            .channels
            .iter()
            .filter(|health| picked.is_none_or(|status| health.status == status))
            .map(|health| {
                let delta = relative_delta(health.messages, health.prev_messages);
                let last_active = (health.status == "dead")
                    .then_some(health.last_active_days_ago)
                    .flatten()
                    .map(|days| {
                        format!(
                            "{}. ",
                            text_with("anx_ch_last_active", &[("days", &written_number(days))])
                        )
                    })
                    .unwrap_or_default();
                Row {
                    name: format!("#{}", health.name),
                    sheet: channel_sheet(ask.visit.guild_id(), &health.channel_id),
                    category: health.category_name.clone(),
                    status: status_label(&health.status),
                    tone: match health.status.as_str() {
                        "dead" | "declining" => "error",
                        "saturated" | "quiet" => "warning",
                        _ => "success",
                    },
                    score: health.score,
                    per_day: written_ratio(health.messages / health.days.max(1.0)),
                    change: delta.map_or_else(
                        || text("anx_delta_new"),
                        |delta| change_in(delta, "percent", "n"),
                    ),
                    authors: written_number(health.authors),
                    median: health
                        .median_response_sec
                        .map_or_else(|| "–".to_string(), duration),
                    unanswered: health
                        .unanswered_rate
                        .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
                    suggestion: format!(
                        "{last_active}{}",
                        health
                            .suggestion
                            .as_deref()
                            .map_or_else(String::new, suggestion)
                    )
                    .trim()
                    .to_string(),
                }
            })
            .collect(),
    })
}

fn status_label(status: &str) -> String {
    match status {
        "dead" => text("anx_ch_dead"),
        "declining" => text("anx_ch_declining"),
        "saturated" => text("anx_ch_saturated"),
        "quiet" => text("anx_ch_quiet"),
        "healthy" => text("anx_ch_healthy"),
        "growing" => text("anx_ch_growing"),
        _ => status.to_string(),
    }
}

fn suggestion(kind: &str) -> String {
    match kind {
        "archive" => text("anx_ch_suggest_archive"),
        "revive" => text("anx_ch_suggest_revive"),
        "split" => text("anx_ch_suggest_split"),
        "merge" => text("anx_ch_suggest_merge"),
        _ => String::new(),
    }
}
