//! Under the curve: the figures of the period, the notes and the unusual days.
use runique::prelude::*;

use super::{
    Card, Shaped,
    metrics::Metric,
    written_figures::{SMALLEST_CHANGE, written_number},
};
use crate::{
    answers::Anomaly,
    drawing::time_series::{Aggregate, Step, trend_percent},
};
use pages_core::dashboard::shared::writing::translated_texts::{
    change_in, short_day, text, text_with,
};

#[derive(Serialize)]
pub(super) struct Fact {
    pub(super) label: String,
    pub(super) value: String,
    sub: String,
    tone: &'static str,
    title: String,
}

#[derive(Serialize)]
pub(super) struct Marker {
    is_note: bool,
    icon: &'static str,
    date: String,
    text: String,
    author: Option<String>,
    /// Where to take the note away, when the member may.
    deletes: Option<String>,
}

impl Card<'_> {
    pub(super) fn visible_anomalies<'b>(
        &'b self,
        metric: &'b Metric,
    ) -> impl Iterator<Item = &'b Anomaly> {
        self.anomalies
            .iter()
            .filter(move |anomaly| Some(anomaly.metric.as_str()) == metric.anomaly_key)
    }

    pub(super) fn markers(&self, metric: &Metric) -> Vec<Marker> {
        let anomalies = self.visible_anomalies(metric).map(|anomaly| Marker {
            is_note: false,
            icon: if anomaly.direction == "up" {
                "trending-up"
            } else {
                "trending-down"
            },
            date: short_day(&anomaly.date_key),
            text: anomaly_text(anomaly, metric),
            author: None,
            deletes: None,
        });
        let notes = self.annotations.iter().map(|note| Marker {
            is_note: true,
            icon: "sticky-note",
            date: short_day(&note.date_key),
            text: note.label.clone(),
            author: note
                .author_name
                .as_ref()
                .map(|name| text_with("anx_note_by", &[("name", name)])),
            deletes: (self.may_delete_any || note.author_id == self.member_id).then(|| {
                format!(
                    "{}/notes/{}/delete",
                    self.here,
                    urlencoding::encode(&note.id)
                )
            }),
        });
        anomalies.chain(notes).collect()
    }
}

pub(super) fn facts(metric: &Metric, shaped: &Shaped, step: Step) -> Vec<Fact> {
    let format = metric.format;
    let values = &shaped.values;
    let total: f64 = values.iter().sum();
    let average = if values.is_empty() {
        0.0
    } else {
        total / values.len() as f64
    };
    let (mut peak, mut low) = (0, 0);
    for (at, value) in values.iter().enumerate() {
        if *value > values[peak] {
            peak = at;
        }
        if *value < values[low] {
            low = at;
        }
    }
    let label_at = |at: usize| shaped.labels.get(at).cloned().unwrap_or_default();
    let value_at = |at: usize| values.get(at).copied().unwrap_or_default();
    let fact = |label: String, value: String, sub: String| Fact {
        label,
        value,
        sub,
        tone: "",
        title: String::new(),
    };
    let is_sum = metric.aggregate == Aggregate::Sum;
    let mut facts = vec![fact(
        text(if is_sum {
            "anx_fact_total"
        } else {
            "anx_fact_average"
        }),
        format(if is_sum { total } else { average }),
        String::new(),
    )];
    if is_sum {
        let average_label = match step {
            Step::Hour => "anx_fact_avg_hour",
            Step::Week => "anx_fact_avg_week",
            Step::Month => "anx_fact_avg_month",
            Step::Auto | Step::Day => "anx_fact_avg_day",
        };
        facts.push(fact(
            text(average_label),
            format((average * 10.0).round() / 10.0),
            String::new(),
        ));
    }
    facts.push(fact(
        text("anx_fact_peak"),
        format(value_at(peak)),
        label_at(peak),
    ));
    if !is_sum {
        facts.push(fact(
            text("anx_fact_min"),
            format(value_at(low)),
            label_at(low),
        ));
    }
    let trend = trend_percent(values);
    let tone = match trend {
        Some(trend) if trend.abs() >= SMALLEST_CHANGE => {
            if (trend > 0.0) != metric.invert {
                "success"
            } else {
                "error"
            }
        }
        _ => "",
    };
    facts.push(Fact {
        label: text("anx_fact_trend"),
        value: trend.map_or_else(
            || text("anx_delta_new"),
            |trend| change_in(trend, "percent", "n"),
        ),
        sub: text("anx_trend_vs_start"),
        tone,
        title: text("anx_trend_vs_start"),
    });
    facts
}

pub(super) fn anomaly_text(anomaly: &Anomaly, metric: &Metric) -> String {
    let format = metric.format;
    let key = if anomaly.direction == "up" {
        "anx_anomaly_up"
    } else {
        "anx_anomaly_down"
    };
    let base = text_with(
        key,
        &[
            ("value", &format(anomaly.value)),
            ("expected", &format(anomaly.expected)),
        ],
    );
    let Some(driver) = &anomaly.driver else {
        return base;
    };
    let channel = driver
        .name
        .clone()
        .unwrap_or_else(|| text("anx_channel_deleted"));
    let share = format!("{} %", written_number(driver.share));
    format!(
        "{base}, {}",
        text_with(
            "anx_anomaly_driver",
            &[("channel", &channel), ("share", &share)]
        )
    )
}
