//! What the members talk about: the topics, and the main one of each channel.
use runique::prelude::*;

use super::bot_answers::Topics;
use page_aegis::topic_label;
use server_analytics_frame::drawing::chart_card::written_number;
use tools::{
    figures::charts::spark,
    writing::translated_texts::{decimal, percent, text, text_with},
};

#[derive(Serialize)]
pub(super) struct TopicRow {
    label: String,
    messages: String,
    share: String,
    change: String,
    spark: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ChannelTopicRow {
    name: String,
    topic: String,
}

/// How many points the share gained or lost since the period before.
fn change(share: Option<f64>, before: Option<f64>) -> String {
    let (Some(share), Some(before)) = (share, before) else {
        return "—".to_string();
    };
    let points = ((share - before) * 10.0).round() / 10.0;
    let sign = if points > 0.0 { "+" } else { "" };
    let value = format!("{sign}{}", decimal(points, 1));
    text_with("aegis_topics_points", &[("value", &value)])
}

pub(super) fn topic_rows(topics: &Topics) -> Vec<TopicRow> {
    topics
        .items
        .iter()
        .map(|item| TopicRow {
            label: topic_label(&item.topic),
            messages: written_number(item.messages),
            share: item
                .share
                .map_or_else(|| "—".to_string(), |share| percent(share, 1)),
            change: change(item.share, item.previous_share),
            spark: spark(&item.spark),
        })
        .collect()
}

pub(super) fn channel_topics(topics: &Topics) -> Vec<ChannelTopicRow> {
    topics
        .channels
        .iter()
        .map(|channel| ChannelTopicRow {
            name: channel_name(channel.name.as_deref()),
            topic: topic_label(&channel.topic),
        })
        .collect()
}

pub(super) fn channel_name(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("#{name}"),
        None => format!("#{}", text("aegis_unknown_channel")),
    }
}
