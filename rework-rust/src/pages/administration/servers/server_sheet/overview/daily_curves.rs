//! The curves of the server, day by day.
use crate::server_sheet::{Picked, answer::Day};
use administration_frame::{
    curves::{BLUE, Drawn, GREEN, ORANGE, YELLOW, whole_number_text},
    figures::voice,
};
use tools::{
    figures::charts::{self, Chart, Layer},
    writing::translated_texts::{short_day, text},
};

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
