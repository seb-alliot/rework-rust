//! The scale of a score, from calm to dangerous.
use runique::prelude::*;

use tools::writing::translated_texts::{labeled, text};

/// The scale of toxicity, as `components/aegis/scale.html` takes it.
#[derive(Serialize)]
pub struct Scale {
    review_width: i64,
    auto_width: i64,
    /// `-1`: no score placed on it.
    marker: i64,
    labels: Vec<ScaleLabel>,
    zone_labels: Vec<String>,
    aria_label: String,
}

#[derive(Serialize)]
struct ScaleLabel {
    position: f64,
    text: String,
}

/// The gap, in points, under which two labels would overlap.
const MIN_GAP: i64 = 8;

impl Scale {
    /// The same with a score placed on it.
    pub(super) fn marked(self, points: i64) -> Self {
        Self {
            marker: points.clamp(0, 100),
            aria_label: format!("{}, {points}", self.aria_label),
            ..self
        }
    }

    pub fn of(review: i64, auto: i64) -> Self {
        let (r, a) = (review.clamp(0, 100), auto.clamp(0, 100));
        let mut labels = vec![ScaleLabel {
            position: 0.0,
            text: "0".into(),
        }];
        if a - r < MIN_GAP {
            labels.push(ScaleLabel {
                position: (r + a) as f64 / 2.0,
                text: format!("{review}–{auto}"),
            });
        } else {
            labels.push(ScaleLabel {
                position: r as f64,
                text: review.to_string(),
            });
            labels.push(ScaleLabel {
                position: a as f64,
                text: auto.to_string(),
            });
        }
        if 100 - a >= MIN_GAP {
            labels.push(ScaleLabel {
                position: 100.0,
                text: "100".into(),
            });
        }
        Self {
            review_width: r,
            auto_width: a,
            marker: -1,
            labels,
            zone_labels: vec![
                text("aegis_zone_none"),
                text("aegis_zone_review"),
                text("aegis_zone_auto"),
            ],
            aria_label: labeled(
                text("aegis_scale_label"),
                format!(
                    "{} {review}, {} {auto}",
                    text("aegis_zone_review"),
                    text("aegis_zone_auto")
                ),
            ),
        }
    }
}

/// `none`, `review` or `auto`: what a score of `points` leads to.
pub fn zone_of(points: i64, review: i64, auto: i64) -> &'static str {
    if points >= auto {
        "auto"
    } else if points >= review {
        "review"
    } else {
        "none"
    }
}

/// A score of 0 to 1, in points.
pub fn points(score: f64) -> i64 {
    (score * 100.0).round() as i64
}

/// The label of an emotion the bot names.
pub fn emotion_label(emotion: &str) -> String {
    match emotion {
        "joy" | "sad" | "anger" | "fear" | "surprise" | "neutral" => {
            text(&format!("aegis_emotion_{emotion}"))
        }
        _ => "—".into(),
    }
}
