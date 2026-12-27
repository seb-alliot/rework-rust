//! The drawing of a measure: its values, the period before, smoothed and foreseen,
//! then the notes and the unusual days on it.
use super::{Card, Metric, Shaped, facts::anomaly_text};
use crate::{
    drawing::time_series::{Forecast, Step, moving_average},
    filters::ChartView,
};
use tools::{
    figures::charts::{Chart, Kind, Plot, Series},
    writing::translated_texts::{short_day, text, text_with},
};

/// `values`, then nothing over the `extra` days foreseen.
fn padded(values: &[f64], extra: usize) -> Vec<Option<f64>> {
    let values = values.iter().map(|value| Some(*value));
    values.chain(std::iter::repeat_n(None, extra)).collect()
}

/// Nothing until the last day known, then what is foreseen.
fn projected(shown: &[f64], values: &[f64]) -> Vec<Option<f64>> {
    let last = shown.last().copied().unwrap_or_default();
    std::iter::repeat_n(None, shown.len().saturating_sub(1))
        .chain(std::iter::once(Some(last)))
        .chain(values.iter().map(|value| Some(*value)))
        .collect()
}

impl Card<'_> {
    pub(super) fn curve(
        &self,
        metric: &Metric,
        shaped: &Shaped,
        projection: Option<&Forecast>,
        step: Step,
    ) -> Chart {
        let settings = self.settings;
        let extra = projection.map_or(0, |projection| projection.values.len());
        let mut names = shaped.labels.clone();
        let mut series = vec![Series {
            label: metric.label.clone(),
            kind: Kind::Main,
            values: padded(&shaped.values, extra),
        }];
        if settings.compare {
            series.push(Series {
                label: text("anx_trend_previous"),
                kind: Kind::Previous,
                values: padded(&shaped.previous, extra),
            });
        }
        if settings.smooth {
            let mut smoothed = moving_average(&shaped.values, step.smoothing_window());
            smoothed.extend(std::iter::repeat_n(None, extra));
            series.push(Series {
                label: text("anx_series_smoothed"),
                kind: Kind::Faded,
                values: smoothed,
            });
        }
        let mut range = None;
        if let Some(projection) = projection {
            names.extend(projection.dates.iter().map(|date| short_day(date)));
            series.push(Series {
                label: text("anx_series_forecast"),
                kind: Kind::Projected,
                values: projected(&shaped.values, &projection.values),
            });
            range = Some([
                projected(&shaped.values, &projection.low),
                projected(&shaped.values, &projection.high),
            ]);
        }
        let mut chart = Plot {
            color: metric.color,
            names,
            series,
            range,
            has_bars: settings.chart_view == ChartView::Bar,
            written: &metric.format,
        }
        .draw();
        self.mark(&mut chart, metric, shaped);
        chart
    }

    fn mark(&self, chart: &mut Chart, metric: &Metric, shaped: &Shaped) {
        for note in self.annotations {
            if let Some(at) = shaped.slot_of(&note.date_key) {
                let label = text_with("anx_note_marker", &[("label", &note.label)]);
                chart.mark(at, "note", label);
            }
        }
        for anomaly in self.visible_anomalies(metric) {
            if let Some(at) = shaped.slot_of(&anomaly.date_key) {
                let tone = if anomaly.direction == "up" {
                    "up"
                } else {
                    "down"
                };
                chart.mark(at, tone, anomaly_text(anomaly, metric));
            }
        }
    }
}
