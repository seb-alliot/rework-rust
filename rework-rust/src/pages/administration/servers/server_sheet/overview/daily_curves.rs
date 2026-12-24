//! The curves of the server, day by day.
use runique::prelude::*;

use super::{BLUE, GREEN, ORANGE, YELLOW, whole_number_text};
use crate::{
    layout::figures::voice,
    servers::server_sheet::{Picked, answer::Day},
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{self, Chart, Layer},
        measures::PageTab,
    },
    writing::translated_texts::{short_day, text},
};

pub const DRAWINGS: [(&str, &str); 2] = [("line", "cns_drawing_line"), ("bar", "cns_drawing_bar")];

#[derive(Serialize)]
pub struct Drawn {
    name: &'static str,
    is_shown: bool,
    chart: Chart,
}

fn layer(series: &[Day], label: &str, color: &'static str, of: fn(&Day) -> f64) -> Layer {
    Layer {
        label: text(label),
        color,
        values: series.iter().map(of).collect(),
    }
}

fn names(series: &[Day]) -> Vec<String> {
    series.iter().map(|day| short_day(&day.date_key)).collect()
}

/// Who came and who left, each day; `None` without two days to draw.
pub fn flow(series: &[Day]) -> Option<Chart> {
    (series.len() > 1)
        .then(|| charts::lines(names(series), flow_layers(series), &whole_number_text))
}

fn flow_layers(series: &[Day]) -> Vec<Layer> {
    vec![
        layer(series, "cns_arrivals", ORANGE, |day| day.joined),
        layer(series, "cns_departures", YELLOW, |day| day.left),
    ]
}

/// The links from one drawing to the other, `picked` being shown.
pub fn drawings(picked: &str, link: impl Fn(&'static str) -> String) -> Vec<PageTab> {
    DRAWINGS
        .iter()
        .map(|(drawing, label)| PageTab {
            label: text(label),
            icon: "",
            href: link(drawing),
            active: *drawing == picked,
        })
        .collect()
}

impl Drawn {
    /// `layers` over `names` in each of the drawings, `picked` being shown.
    pub fn each(
        names: &[String],
        layers: impl Fn() -> Vec<Layer>,
        written: &dyn Fn(f64) -> String,
        picked: &str,
    ) -> Vec<Self> {
        DRAWINGS
            .iter()
            .map(|(name, _)| {
                let draw = if *name == "bar" {
                    charts::grouped
                } else {
                    charts::lines
                };
                Self {
                    name,
                    is_shown: *name == picked,
                    chart: draw(names.to_vec(), layers(), written),
                }
            })
            .collect()
    }
}

/// The curve in each of its drawings.
pub(super) fn drawn(curve: &str, series: &[Day], picked: &Picked) -> Vec<Drawn> {
    if series.len() < 2 {
        return Vec::new();
    }
    let layers = || match curve {
        "messages" => vec![
            layer(series, "cns_messages", BLUE, |day| day.messages),
            layer(series, "cns_active_members", ORANGE, |day| {
                day.active_members
            }),
        ],
        "activeMembers" => vec![layer(series, "cns_active_members", ORANGE, |day| {
            day.active_members
        })],
        "voice" => vec![layer(series, "cns_voice_minutes", GREEN, |day| {
            day.voice_minutes
        })],
        _ => flow_layers(series),
    };
    let written: &dyn Fn(f64) -> String = if curve == "voice" {
        &voice
    } else {
        &whole_number_text
    };
    Drawn::each(&names(series), layers, written, picked.drawing)
}
