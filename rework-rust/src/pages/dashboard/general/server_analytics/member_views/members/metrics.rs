//! The measures of the curve.
use std::collections::HashMap;

use super::bot_answers::{Answer, Day};
use crate::{
    answers::Legacy,
    drawing::{
        chart_card::{Metric, SERIES, ServerTag, relative_delta, written_number},
        time_series::Aggregate,
    },
};
use pages_core::dashboard::shared::writing::translated_texts::text;

pub(super) fn metrics(answer: &Answer, legacy: Option<&Legacy>) -> Vec<Metric> {
    let days = &answer.series;
    let sum = |read: fn(&Day) -> f64| days.iter().map(read).sum::<f64>();
    let average = |read: fn(&Day) -> f64| {
        if days.is_empty() {
            0.0
        } else {
            sum(read) / days.len() as f64
        }
    };
    let last = days.last();
    let net = sum(|day| day.joined) - sum(|day| day.left);
    let previous_net = sum(|day| day.prev_joined) - sum(|day| day.prev_left);
    let metric = |id, label: &str, color, value: String| Metric {
        id,
        label: text(label),
        short: None,
        hint: None,
        color,
        format: written_number,
        value,
        delta: None,
        previous: None,
        invert: false,
        aggregate: Aggregate::Sum,
        daily: Vec::new(),
        prev_daily: Vec::new(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: false,
        tag: None,
    };
    let mut list = vec![
        Metric {
            delta: last
                .filter(|day| day.prev_members > 0.0)
                .and_then(|day| relative_delta(day.members, day.prev_members)),
            aggregate: Aggregate::Average,
            daily: days.iter().map(|day| day.members).collect(),
            prev_daily: days.iter().map(|day| day.prev_members).collect(),
            ..metric(
                "members",
                "anx_mem_count",
                SERIES[0],
                written_number(
                    answer
                        .member_count
                        .or(last.map(|day| day.members))
                        .unwrap_or(0.0),
                ),
            )
        },
        Metric {
            delta: relative_delta(sum(|day| day.joined), sum(|day| day.prev_joined)),
            daily: days.iter().map(|day| day.joined).collect(),
            prev_daily: days.iter().map(|day| day.prev_joined).collect(),
            ..metric(
                "joined",
                "anx_funnel_joined",
                SERIES[2],
                written_number(sum(|day| day.joined)),
            )
        },
        Metric {
            delta: relative_delta(sum(|day| day.left), sum(|day| day.prev_left)),
            invert: true,
            daily: days.iter().map(|day| day.left).collect(),
            prev_daily: days.iter().map(|day| day.prev_left).collect(),
            ..metric(
                "left",
                "anx_growth_left",
                SERIES[1],
                written_number(sum(|day| day.left)),
            )
        },
        Metric {
            delta: if previous_net > 0.0 {
                relative_delta(net, previous_net)
            } else {
                None
            },
            daily: days.iter().map(|day| day.joined - day.left).collect(),
            prev_daily: days
                .iter()
                .map(|day| day.prev_joined - day.prev_left)
                .collect(),
            ..metric(
                "net",
                "anx_metric_net_joins",
                SERIES[3],
                format!(
                    "{}{}",
                    if net > 0.0 { "+" } else { "" },
                    written_number(net)
                ),
            )
        },
        Metric {
            hint: Some(text("anx_mem_peak_online_hint")),
            delta: relative_delta(
                average(|day| day.peak_online),
                average(|day| day.prev_peak_online),
            ),
            aggregate: Aggregate::Average,
            daily: days.iter().map(|day| day.peak_online).collect(),
            prev_daily: days.iter().map(|day| day.prev_peak_online).collect(),
            ..metric(
                "online",
                "anx_mem_peak_online",
                SERIES[6],
                written_number(average(|day| day.peak_online).round()),
            )
        },
    ];
    if let Some(legacy) = legacy
        && let Some(clan_tag) = &legacy.clan_tag
    {
        // The evening counts when they exist, else rebuilt from the arrival dates.
        let measured = answer.tag.is_some();
        let by_day: HashMap<String, f64> = legacy
            .daily_trend
            .iter()
            .map(|day| {
                (
                    day.date_key.chars().take(10).collect(),
                    day.tagged_members_count,
                )
            })
            .collect();
        if measured || !by_day.is_empty() {
            let tagged: Vec<f64> = days
                .iter()
                .map(|day| {
                    if measured {
                        day.tag_holders.unwrap_or(0.0)
                    } else {
                        by_day.get(&day.date_key).copied().unwrap_or(0.0)
                    }
                })
                .collect();
            let value = legacy
                .clan_tagged_members_count
                .or(tagged.last().copied())
                .unwrap_or(0.0);
            list.push(Metric {
                aggregate: Aggregate::Average,
                daily: tagged,
                tag: Some(ServerTag {
                    text: clan_tag.clone(),
                    badge_url: legacy.clan_tag_badge_url.clone().unwrap_or_default(),
                }),
                ..metric("tag", "mcm_server_tag", SERIES[4], written_number(value))
            });
        }
    }
    list
}
