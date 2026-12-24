//! The climate of the member's messages (Kotbo × AegisAI), as
//! `MemberClimateCard.svelte`: `components/aegis/member_climate_card.html`.
use chrono_tz::Tz;
use runique::prelude::*;

use page_aegis::{emotion_label, points};
use pages_core::dashboard::shared::{
    figures::charts::spark_within,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, percent, text},
    },
};

/// The frame of the curve in the component.
const CURVE_WIDTH: f64 = 280.0;
const CURVE_HEIGHT: f64 = 32.0;
/// The emotions, from the lightest, and their colours.
const EMOTIONS: [(&str, &str); 6] = [
    ("joy", "var(--success-color)"),
    ("surprise", "var(--warning-color)"),
    ("neutral", "var(--on-surface-variant)"),
    ("sad", "var(--series-1)"),
    ("fear", "var(--series-4)"),
    ("anger", "var(--error-color)"),
];

/// The `climate` of `/members/{id}/summary`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Climate {
    days: Vec<Day>,
    summary: Totals,
    detections: Vec<Detection>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Day {
    toxic: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    analyzed: i64,
    toxic: i64,
    avg_toxicity: Option<f64>,
    emotions: HashMap<String, f64>,
    dominant: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Detection {
    kind: String,
    status: String,
    toxicity: Option<f64>,
    created_at: Option<DateTime<Utc>>,
    excerpt: Option<String>,
}

#[derive(Serialize)]
pub struct ClimateCard {
    has_data: bool,
    metrics: Vec<Metric>,
    points: String,
    /// The shares of the emotions, read out in place of the bar.
    emotions_label: String,
    emotions: Vec<Share>,
    detections: Vec<ShownDetection>,
}

#[derive(Serialize)]
struct Metric {
    label: String,
    value: String,
    /// Said after it, quieter: what it is out of.
    total: Option<String>,
    tone: &'static str,
    color: Option<&'static str>,
}

#[derive(Serialize)]
struct Share {
    label: String,
    percent: f64,
    percent_label: String,
    color: &'static str,
}

#[derive(Serialize)]
struct ShownDetection {
    kind: String,
    toxicity: Option<i64>,
    status: String,
    date: Option<LocalDate>,
    excerpt: Option<String>,
}

impl Climate {
    pub fn card(self, zone: &Tz) -> ClimateCard {
        let totals = &self.summary;
        let count = |emotion: &str| totals.emotions.get(emotion).copied().unwrap_or_default();
        let all: f64 = EMOTIONS.iter().map(|(emotion, _)| count(emotion)).sum();
        let emotions: Vec<Share> = EMOTIONS
            .iter()
            .filter(|_| all > 0.0)
            .map(|&(emotion, color)| {
                let share = count(emotion) / all * 100.0;
                Share {
                    label: emotion_label(emotion),
                    percent: share,
                    percent_label: percent(share, 1),
                    color,
                }
            })
            .collect();
        let toxic: Vec<f64> = self.days.iter().map(|day| day.toxic).collect();
        ClimateCard {
            has_data: totals.analyzed > 0 || !self.detections.is_empty(),
            metrics: metrics(totals),
            points: spark_within(&toxic, CURVE_WIDTH, CURVE_HEIGHT).unwrap_or_default(),
            emotions_label: emotions
                .iter()
                .map(|share| format!("{} {}", share.label, share.percent_label))
                .collect::<Vec<_>>()
                .join(", "),
            emotions,
            detections: self
                .detections
                .into_iter()
                .map(|detection| detection.shown(zone))
                .collect(),
        }
    }
}

fn metrics(totals: &Totals) -> Vec<Metric> {
    let dominant = totals.dominant.as_deref();
    vec![
        Metric {
            label: text("aegis_metric_avg"),
            value: totals.avg_toxicity.map_or_else(
                || "—".to_string(),
                |average| format!("{} / 100", number(average.round() as i64)),
            ),
            total: None,
            tone: "",
            color: None,
        },
        Metric {
            label: text("aegis_metric_toxic"),
            value: number(totals.toxic),
            total: Some(format!("/ {}", number(totals.analyzed))),
            tone: if totals.toxic > 0 { "danger" } else { "" },
            color: None,
        },
        Metric {
            label: text("aegis_metric_dominant"),
            value: emotion_label(dominant.unwrap_or_default()),
            total: None,
            tone: "",
            color: EMOTIONS
                .iter()
                .find(|(emotion, _)| dominant == Some(*emotion))
                .map(|(_, color)| *color),
        },
    ]
}

impl Detection {
    fn shown(self, zone: &Tz) -> ShownDetection {
        ShownDetection {
            kind: text(match self.kind.as_str() {
                "HARASSMENT" => "aegis_kind_HARASSMENT",
                "CONFLICT" => "aegis_kind_CONFLICT",
                "DISTRESS" => "aegis_kind_DISTRESS",
                _ => "aegis_kind_TOXIC",
            }),
            toxicity: self.toxicity.map(points),
            status: text(match self.status.as_str() {
                "AUTO" => "aegis_status_AUTO",
                "CONFIRMED" => "aegis_status_CONFIRMED",
                "DISMISSED" => "aegis_status_DISMISSED",
                _ => "aegis_status_PENDING",
            }),
            date: self
                .created_at
                .map(|date| LocalDate::of(&date, Written::DayAndTime, zone)),
            excerpt: self.excerpt.filter(|excerpt| !excerpt.is_empty()),
        }
    }
}
