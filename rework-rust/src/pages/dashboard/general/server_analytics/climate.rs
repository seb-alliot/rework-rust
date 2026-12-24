//! Climate (Kotbo × AegisAI): how toxic the exchanges are and what they feel
//! like. The curve card (share of toxic messages, their count, the average,
//! what was analysed), the emotions day by day, the touchy hours, the
//! sharpest channels, the members over the threshold and what became of the
//! detections. The bot counts in UTC: the day × hour grid is brought to the
//! server's time.
use chrono::{Offset, Utc};
use runique::prelude::*;

use super::{
    answers::Anomaly,
    chart_card::{
        Card, ChartCard, Metric, SERIES, SERIES_NEUTRAL, day_and_month, relative_delta,
        written_number,
    },
    overview::{Ask, read_annotations},
    parts::{Bar, bars},
    time_series::Aggregate,
};
use crate::guild::analytics;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::{Chart, Layer, spark, stacked},
    measures::{Change, Figure},
    page_links::link_to,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{percent, text},
};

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

/// What the bot answers to `/analytics/climate`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    enabled: bool,
    current: Summary,
    previous: Summary,
    daily: Vec<Day>,
    previous_daily: Vec<Day>,
    /// By day from Monday, then by hour, in UTC.
    heatmap: Vec<Vec<Slot>>,
    channels: Vec<Channel>,
    members: Vec<Member>,
    detections: Detections,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Summary {
    analyzed: f64,
    toxic: f64,
    severe: f64,
    toxic_rate: Option<f64>,
    avg_toxicity: Option<f64>,
    emotions: HashMap<String, f64>,
    dominant: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    analyzed: f64,
    toxic: f64,
    toxic_rate: Option<f64>,
    avg_toxicity: Option<f64>,
    joy: f64,
    surprise: f64,
    sad: f64,
    fear: f64,
    anger: f64,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
struct Slot {
    analyzed: f64,
    toxic: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Channel {
    name: Option<String>,
    analyzed: f64,
    toxic: f64,
    toxic_rate: Option<f64>,
    avg_toxicity: Option<f64>,
    dominant: Option<String>,
    spark: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Member {
    user_id: String,
    name: Option<String>,
    avatar: Option<String>,
    toxic: f64,
    toxic_rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Detections {
    by_kind: HashMap<String, f64>,
    by_status: HashMap<String, f64>,
    total: f64,
    false_positive_rate: Option<f64>,
}

/// What `components/analytics/climate.html` shows.
#[derive(Serialize)]
pub struct Climate {
    /// Nothing was analysed: Aegis is off, and where to turn it on.
    off_settings: Option<String>,
    /// Nothing was analysed though it is on.
    is_empty: bool,
    card: Option<ChartCard>,
    figures: Vec<Figure>,
    emotions: Option<Chart>,
    mix: Vec<Mood>,
    mix_label: String,
    hours: Vec<String>,
    heat: Vec<HeatRow>,
    channels: Vec<ChannelRow>,
    members: Vec<MemberRow>,
    kinds: Vec<Bar>,
    statuses: Vec<Bar>,
}

#[derive(Serialize)]
struct Mood {
    label: String,
    color: &'static str,
    share: f64,
    share_label: String,
}

#[derive(Serialize)]
struct HeatRow {
    day: String,
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct HeatCell {
    /// How much of the error colour fills it, in percent; none when calm.
    strength: Option<i64>,
    is_strong: bool,
    title: String,
}

#[derive(Serialize)]
struct ChannelRow {
    name: String,
    /// The length of its bar, in percent.
    bar: f64,
    toxic: String,
    analyzed: String,
    rate: String,
    is_high: bool,
    average: String,
    mood: Option<Mood>,
    spark: Option<String>,
}

#[derive(Serialize)]
struct MemberRow {
    rank: usize,
    member: ShownMember,
    rate: String,
    toxic: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Climate> {
    let settings = ask.settings;
    let path = format!("/analytics/climate?{}", settings.period_query());
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            analytics::climate::read(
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
    };
    if now.analyzed == 0.0 && before.analyzed == 0.0 {
        if answer.enabled {
            climate.is_empty = true;
        } else {
            climate.off_settings = Some(link_to(ask.visit.guild_id(), "/security/aegis"));
        }
        return Some(climate);
    }

    let pick = |days: &[Day], read: fn(&Day) -> f64| days.iter().map(read).collect::<Vec<f64>>();
    let both = |now: Option<f64>, before: Option<f64>| match (now, before) {
        (Some(now), Some(before)) => relative_delta(now, before),
        _ => None,
    };
    let metric =
        |id, label: &str, color, format: fn(f64) -> String, read: fn(&Day) -> f64| Metric {
            id,
            label: text(label),
            short: None,
            hint: None,
            color,
            format,
            value: String::new(),
            delta: None,
            previous: None,
            invert: true,
            aggregate: Aggregate::Sum,
            daily: pick(&answer.daily, read),
            prev_daily: pick(&answer.previous_daily, read),
            hourly: None,
            breakdown: None,
            anomaly_key: None,
            forecast: false,
            tag: None,
        };
    let metrics = vec![
        Metric {
            hint: Some(text("aegis_metric_toxic_rate_hint")),
            value: now.toxic_rate.map_or_else(|| "—".to_string(), written_rate),
            delta: both(now.toxic_rate, before.toxic_rate),
            aggregate: Aggregate::Average,
            ..metric(
                "toxicRate",
                "aegis_metric_toxic_rate",
                ERROR,
                written_rate,
                |day| day.toxic_rate.unwrap_or_default(),
            )
        },
        Metric {
            value: written_number(now.toxic),
            delta: relative_delta(now.toxic, before.toxic),
            ..metric(
                "toxic",
                "aegis_metric_toxic",
                ERROR,
                written_number,
                |day| day.toxic,
            )
        },
        Metric {
            value: now.avg_toxicity.map_or_else(
                || "—".to_string(),
                |average| format!("{} / 100", written_points(average)),
            ),
            delta: both(now.avg_toxicity, before.avg_toxicity),
            aggregate: Aggregate::Average,
            ..metric(
                "avgToxicity",
                "aegis_metric_avg",
                SERIES[3],
                written_points,
                |day| day.avg_toxicity.unwrap_or_default(),
            )
        },
        Metric {
            value: written_number(now.analyzed),
            delta: relative_delta(now.analyzed, before.analyzed),
            invert: false,
            ..metric(
                "analyzed",
                "aegis_metric_analyzed",
                SERIES[0],
                written_number,
                |day| day.analyzed,
            )
        },
    ];
    let no_anomalies: &[Anomaly] = &[];
    climate.card = Card {
        settings,
        tab: "climate",
        metrics,
        dates: answer
            .daily
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations: &annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: false,
        here: ask.here.clone(),
    }
    .draw(None, None);

    let detections = &answer.detections;
    climate.figures = vec![
        Figure::new(
            "aegis_metric_dominant",
            emotion_label(now.dominant.as_deref().unwrap_or_default()),
        ),
        Figure::new("aegis_zone_auto", written_number(now.severe)).changed(
            settings
                .compare
                .then(|| Change::since(now.severe, before.severe).inverted()),
        ),
        Figure::new("aegis_detections_title", written_number(detections.total)),
        Figure::new(
            "aegis_metric_false_positive",
            detections
                .false_positive_rate
                .map_or_else(|| "—".to_string(), written_rate),
        )
        .hint(text("aegis_metric_false_positive_hint")),
    ];

    let mood_of = |day: &Day, emotion: &str| match emotion {
        "joy" => day.joy,
        "surprise" => day.surprise,
        "sad" => day.sad,
        "fear" => day.fear,
        _ => day.anger,
    };
    climate.emotions = Some(stacked(
        answer
            .daily
            .iter()
            .map(|day| day_and_month(&day.date_key))
            .collect(),
        EMOTIONS
            .iter()
            .filter(|(emotion, _)| *emotion != "neutral")
            .map(|(emotion, color)| Layer {
                label: emotion_label(emotion),
                color,
                values: answer
                    .daily
                    .iter()
                    .map(|day| mood_of(day, emotion))
                    .collect(),
            })
            .collect(),
        &written_number,
    ));
    let felt = |emotion: &str| now.emotions.get(emotion).copied().unwrap_or_default();
    let whole: f64 = EMOTIONS.iter().map(|(emotion, _)| felt(emotion)).sum();
    climate.mix = EMOTIONS
        .iter()
        .map(|(emotion, color)| {
            let share = if whole > 0.0 {
                felt(emotion) / whole * 100.0
            } else {
                0.0
            };
            Mood {
                label: emotion_label(emotion),
                color,
                share,
                share_label: written_rate(share),
            }
        })
        .collect();
    climate.mix_label = climate
        .mix
        .iter()
        .map(|mood| format!("{} {}", mood.label, mood.share_label))
        .collect::<Vec<_>>()
        .join(", ");

    let offset = (f64::from(
        Utc::now()
            .with_timezone(ask.zone)
            .offset()
            .fix()
            .local_minus_utc(),
    ) / 3600.0)
        .round() as i64;
    let mut grid = [[Slot::default(); 24]; 7];
    for (day, row) in answer.heatmap.iter().enumerate().take(7) {
        for (hour, slot) in row.iter().enumerate().take(24) {
            let moved = ((day * 24 + hour) as i64 + offset).rem_euclid(168) as usize;
            let target = &mut grid[moved / 24][moved % 24];
            target.analyzed += slot.analyzed;
            target.toxic += slot.toxic;
        }
    }
    let rate_of = |slot: &Slot| {
        if slot.analyzed > 0.0 {
            slot.toxic / slot.analyzed
        } else {
            0.0
        }
    };
    let highest = grid.iter().flatten().map(rate_of).fold(0.0001, f64::max);
    climate.hours = (0..24)
        .map(|hour| {
            if hour % 3 == 0 {
                format!("{hour}h")
            } else {
                String::new()
            }
        })
        .collect();
    climate.heat = grid
        .iter()
        .zip(DAYS)
        .map(|(row, day)| {
            let day = text(day);
            HeatRow {
                cells: row
                    .iter()
                    .enumerate()
                    .map(|(hour, slot)| {
                        let strength = (slot.analyzed > 0.0 && slot.toxic > 0.0).then(|| {
                            (12.0 + (rate_of(slot) / highest).min(1.0) * 78.0).round() as i64
                        });
                        HeatCell {
                            strength,
                            is_strong: strength.is_some_and(|strength| strength > 55),
                            title: format!(
                                "{day} {hour} h : {} ({} / {})",
                                if slot.analyzed > 0.0 {
                                    written_rate(rate_of(slot) * 100.0)
                                } else {
                                    "—".to_string()
                                },
                                written_number(slot.toxic),
                                written_number(slot.analyzed)
                            ),
                        }
                    })
                    .collect(),
                day,
            }
        })
        .collect();

    let most_toxic = answer
        .channels
        .iter()
        .map(|channel| channel.toxic)
        .fold(1.0, f64::max);
    climate.channels = answer
        .channels
        .iter()
        .map(|channel| ChannelRow {
            name: format!(
                "#{}",
                channel
                    .name
                    .clone()
                    .unwrap_or_else(|| text("aegis_unknown_channel"))
            ),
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
            mood: channel.dominant.as_deref().map(|emotion| Mood {
                label: emotion_label(emotion),
                color: EMOTIONS
                    .iter()
                    .find(|(known, _)| *known == emotion)
                    .map_or(SERIES_NEUTRAL, |(_, color)| *color),
                share: 0.0,
                share_label: String::new(),
            }),
            spark: spark(&channel.spark),
        })
        .collect();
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
    let counted = |counts: &HashMap<String, f64>, names: [(&str, &str); 4]| {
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
    };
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

/// The name of an emotion the bot knows; a dash for another.
fn emotion_label(emotion: &str) -> String {
    match emotion {
        "joy" => text("aegis_emotion_joy"),
        "sad" => text("aegis_emotion_sad"),
        "anger" => text("aegis_emotion_anger"),
        "fear" => text("aegis_emotion_fear"),
        "surprise" => text("aegis_emotion_surprise"),
        "neutral" => text("aegis_emotion_neutral"),
        _ => "—".to_string(),
    }
}

fn written_rate(value: f64) -> String {
    percent(value, 1)
}

/// A score out of 100, to one decimal.
fn written_points(value: f64) -> String {
    written_number((value * 10.0).round() / 10.0)
}
