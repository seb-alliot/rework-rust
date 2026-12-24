//! How the views split a whole: a bar of shares with its legend, lists of
//! bars as long as their value.
use runique::prelude::*;

use super::chart_card::written_number;
use pages_core::dashboard::shared::writing::translated_texts::percent;

/// `part` in percent of `whole`; 0 out of nothing.
pub fn share_of(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        part / whole * 100.0
    } else {
        0.0
    }
}

/// A part of `components/analytics/share_bar.html`.
#[derive(Serialize)]
pub struct Share {
    label: String,
    color: &'static str,
    value: f64,
    percent: f64,
    percent_label: String,
    count_label: String,
}

/// The parts of a whole, and the whole.
#[derive(Serialize)]
pub struct Shares {
    segments: Vec<Share>,
    total: f64,
}

impl Shares {
    pub fn of(parts: Vec<(String, &'static str, f64)>) -> Self {
        let total: f64 = parts.iter().map(|(_, _, value)| value).sum();
        Self {
            segments: parts
                .into_iter()
                .map(|(label, color, value)| {
                    let share = share_of(value, total);
                    Share {
                        label,
                        color,
                        value,
                        percent: share,
                        percent_label: percent(share, 1),
                        count_label: written_number(value),
                    }
                })
                .collect(),
            total,
        }
    }
}

/// An item of `components/analytics/bar_list.html`, or of the lists of
/// Contenu that show an image before it.
#[derive(Serialize, Default)]
pub struct Bar {
    pub label: String,
    pub sub: Option<String>,
    pub value_label: String,
    /// The length of its bar, in percent.
    pub percent: f64,
    pub color: Option<&'static str>,
    /// Shown before it: an emoji, a sticker.
    pub image: Option<String>,
    pub glyph: Option<String>,
    /// Said after it, small.
    pub tag: Option<String>,
    pub ban: Option<Ban>,
    /// The sheet of the channel or of the server it is about.
    pub href: Option<String>,
}

/// The button that forbids an emoji or a sticker, or lifts it.
#[derive(Serialize)]
pub struct Ban {
    pub label: String,
    /// What is forbidden: `EmojiBan::PICKED`.
    pub picked: Option<String>,
    /// Where it is allowed again.
    pub removes: Option<String>,
}

/// `items` as bars against the largest, or against `most` when given: each a
/// label, a value and what is written of it.
pub fn bars(items: Vec<Bar>, values: &[f64], most: Option<f64>) -> Vec<Bar> {
    let most = most.unwrap_or_else(|| values.iter().copied().fold(1.0, f64::max));
    items
        .into_iter()
        .zip(values)
        .map(|(bar, value)| Bar {
            percent: (value / most * 100.0).clamp(1.5, 100.0),
            ..bar
        })
        .collect()
}
