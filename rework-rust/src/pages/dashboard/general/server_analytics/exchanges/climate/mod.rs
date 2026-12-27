//! Climate (Kotbo × AegisAI): how toxic the exchanges are and what they feel
//! like. The curve card (share of toxic messages, their count, the average,
//! what was analysed), the emotions day by day, the touchy hours, the
//! sharpest channels, the members over the threshold and what became of the
//! detections. The bot counts in UTC: the day × hour grid is brought to the
mod bot_answers;
mod curve;
mod emotions;
mod page_parts;
mod topics;
mod touchy_hours;

use runique::prelude::*;

use bot_answers::{Answer, Channel};
use curve::curve_card;
use dashboard_frame::people::shown_members::MemberFiles;
use emotions::{emotion_label, emotions_by_day, emotions_mix};
use guild_analytics as analytics;
use page_parts::{ChannelMood, ChannelRow, MemberRow, ViewChoice};
use server_analytics_frame::{
    drawing::{
        chart_card::{SERIES_NEUTRAL, written_number},
        parts::{Bar, bars},
    },
    overview::{Ask, read_annotations},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::spark,
        measures::{Change, Figure},
    },
    page::page_links::link_to,
    writing::translated_texts::{percent, text},
};
use topics::{channel_name, channel_topics, topic_rows};
use touchy_hours::{heat_rows, hour_labels};

pub use page_parts::Climate;

const ERROR: &str = "var(--error-color)";

/// The emotions, from the lightest, and their colours.
const EMOTIONS: [(&str, &str); 6] = [
    ("joy", "var(--success-color)"),
    ("surprise", "var(--warning-color)"),
    ("neutral", SERIES_NEUTRAL),
    ("sad", "var(--series-1)"),
    ("fear", "var(--series-4)"),
    ("anger", ERROR),
];

/// The models, each with its own view: they aren't mixed.
const VIEWS: [(&str, &str); 3] = [
    ("toxicity", "aegis_view_toxicity"),
    ("emotions", "aegis_view_emotions"),
    ("topics", "aegis_view_topics"),
];

const DAYS: [&str; 7] = [
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
    "anx_day_sun",
];

/// From this share of toxic messages, a channel's rate is shown as worrying.
const HIGH_RATE: f64 = 5.0;

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Climate> {
    let settings = ask.settings;
    let path = format!("/analytics/climate?{}", settings.period_query());
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            analytics::conversation::climate::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        read_annotations(ask)
    );
    let answer = answer?;
    let (now, before) = (&answer.current, &answer.previous);
    let mut climate = Climate {
        off_settings: None,
        is_empty: false,
        views: Vec::new(),
        card: None,
        figures: Vec::new(),
        emotions: None,
        mix: Vec::new(),
        mix_label: String::new(),
        hours: Vec::new(),
        heat: Vec::new(),
        channels: Vec::new(),
        members: Vec::new(),
        kinds: Vec::new(),
        statuses: Vec::new(),
        moods: Vec::new(),
        topics: Vec::new(),
        channel_topics: Vec::new(),
    };
    let counted_messages = [
        now.analyzed,
        before.analyzed,
        now.emotion_analyzed,
        answer.topics.classified,
    ];
    if counted_messages.iter().all(|count| *count == 0.0) {
        if answer.enabled {
            climate.is_empty = true;
        } else {
            climate.off_settings = Some(link_to(ask.visit.guild_id(), "/security/aegis"));
        }
        return Some(climate);
    }

    climate.views = VIEWS
        .into_iter()
        .map(|(value, label)| ViewChoice {
            value,
            label: text(label),
        })
        .collect();
    climate.card = curve_card(ask, &answer, &annotations);

    let detections = &answer.detections;
    climate.figures = figures(&answer, settings.compare);

    climate.emotions = Some(emotions_by_day(&answer.daily));
    climate.mix = emotions_mix(&now.emotions);
    climate.mix_label = climate
        .mix
        .iter()
        .map(|mood| format!("{} {}", mood.label, mood.share_label))
        .collect::<Vec<_>>()
        .join(", ");

    climate.hours = hour_labels();
    climate.heat = heat_rows(&answer.heatmap, ask.zone);

    climate.channels = channel_rows(&answer.channels);
    climate.moods = channel_moods(&answer.channels);
    climate.topics = topic_rows(&answer.topics);
    climate.channel_topics = channel_topics(&answer.topics);
    climate.members = answer
        .members
        .iter()
        .enumerate()
        .map(|(at, member)| MemberRow {
            rank: at + 1,
            member: members.show(
                &member.user_id,
                member.name.as_deref(),
                member.avatar.as_deref(),
            ),
            rate: member.toxic_rate.map(written_rate).unwrap_or_default(),
            toxic: written_number(member.toxic),
        })
        .collect();
    climate.kinds = counted(
        &detections.by_kind,
        [
            ("TOXIC", "aegis_kind_TOXIC"),
            ("HARASSMENT", "aegis_kind_HARASSMENT"),
            ("CONFLICT", "aegis_kind_CONFLICT"),
            ("DISTRESS", "aegis_kind_DISTRESS"),
        ],
    );
    climate.statuses = counted(
        &detections.by_status,
        [
            ("AUTO", "aegis_status_AUTO"),
            ("PENDING", "aegis_status_PENDING"),
            ("CONFIRMED", "aegis_status_CONFIRMED"),
            ("DISMISSED", "aegis_status_DISMISSED"),
        ],
    );
    Some(climate)
}

fn figures(answer: &Answer, compare: bool) -> Vec<Figure> {
    let (now, before) = (&answer.current, &answer.previous);
    let detections = &answer.detections;
    vec![
        Figure::new("aegis_zone_auto", written_number(now.severe))
            .changed(compare.then(|| Change::since(now.severe, before.severe).inverted())),
        Figure::new("aegis_detections_title", written_number(detections.total)),
        Figure::new(
            "aegis_metric_false_positive",
            detections
                .false_positive_rate
                .map_or_else(|| "—".to_string(), written_rate),
        )
        .hint(text("aegis_metric_false_positive_hint")),
    ]
}

fn written_rate(value: f64) -> String {
    percent(value, 1)
}

/// A score out of 100, to one decimal.
fn written_points(value: f64) -> String {
    written_number((value * 10.0).round() / 10.0)
}

/// The sharpest channels, against the most toxic one.
fn channel_rows(channels: &[Channel]) -> Vec<ChannelRow> {
    let most_toxic = channels
        .iter()
        .map(|channel| channel.toxic)
        .fold(1.0, f64::max);
    channels
        .iter()
        .map(|channel| ChannelRow {
            name: channel_name(channel.name.as_deref()),
            bar: (channel.toxic / most_toxic * 100.0).max(2.0),
            toxic: written_number(channel.toxic),
            analyzed: written_number(channel.analyzed),
            rate: channel
                .toxic_rate
                .map_or_else(|| "—".to_string(), written_rate),
            is_high: channel.toxic_rate.is_some_and(|rate| rate >= HIGH_RATE),
            average: channel
                .avg_toxicity
                .map_or_else(|| "—".to_string(), written_points),
            spark: spark(&channel.spark),
        })
        .collect()
}

/// The main emotion of each channel that has one.
fn channel_moods(channels: &[Channel]) -> Vec<ChannelMood> {
    channels
        .iter()
        .filter_map(|channel| {
            let emotion = channel.dominant.as_deref()?;
            Some(ChannelMood {
                name: channel_name(channel.name.as_deref()),
                label: emotion_label(emotion),
                color: EMOTIONS
                    .iter()
                    .find(|(known, _)| *known == emotion)
                    .map_or(SERIES_NEUTRAL, |(_, color)| *color),
            })
        })
        .collect()
}

/// The detections by kind or by state, those that happened only.
fn counted(counts: &HashMap<String, f64>, names: [(&str, &str); 4]) -> Vec<Bar> {
    let kept: Vec<(String, f64)> = names
        .iter()
        .filter_map(|(key, label)| {
            let count = counts.get(*key).copied().unwrap_or_default();
            (count > 0.0).then(|| (text(label), count))
        })
        .collect();
    let values: Vec<f64> = kept.iter().map(|(_, count)| *count).collect();
    bars(
        kept.into_iter()
            .map(|(label, count)| Bar {
                label,
                value_label: written_number(count),
                ..Bar::default()
            })
            .collect(),
        &values,
        None,
    )
}
