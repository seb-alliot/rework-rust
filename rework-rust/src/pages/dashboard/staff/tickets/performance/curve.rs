//! The curve of the period and the figures that pick its measure.
use super::{
    Links,
    bot_answers::{DailySeries, Stats},
    in_minutes, ninetieth_percentile_text,
    staff_table::rating,
};
use tools::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, MetricTab},
    },
    writing::translated_texts::{number, short_day, text, text_with},
};

impl Links<'_> {
    pub(super) fn metric(&self, measure: &Measure, stats: &Stats, is_compared: bool) -> MetricTab {
        let (now, before) = (measure.now)(stats);
        let recent: Vec<f64> = (measure.daily)(&stats.daily.current)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect();
        let change = now
            .zip(before)
            .filter(|_| is_compared)
            .map(|(now, before)| Change::since(now, before))
            .map(|change| {
                if measure.is_delay {
                    change.inverted()
                } else {
                    change
                }
            });
        MetricTab {
            change,
            hint: (measure.hint)(stats),
            href: self.with(|asked| asked.metric = measure.id),
            active: measure.id == self.asked.metric,
            ..MetricTab::new(
                text(measure.label),
                (measure.written)(now),
                &recent,
                measure.color,
            )
        }
    }

    pub(super) fn chart(&self, stats: &Stats, is_compared: bool) -> Chart {
        let shown = Measure::called(self.asked.metric);
        let current = (shown.daily)(&stats.daily.current);
        let before = is_compared.then(|| {
            let mut before = (shown.daily)(&stats.daily.previous);
            before.truncate(current.len());
            Series {
                label: text("th_previous_period"),
                kind: Kind::Previous,
                values: before,
            }
        });
        let current = Series {
            label: text(shown.label),
            kind: Kind::Main,
            values: current,
        };
        Plot {
            color: shown.color,
            names: stats.daily.dates.iter().map(|day| short_day(day)).collect(),
            series: std::iter::once(current).chain(before).collect(),
            range: None,
            // Counts read better as bars, delays and ratings as a curve.
            has_bars: !shown.is_delay && shown.id != "satisfaction",
            written: &|value| (shown.written)(Some(value)),
        }
        .draw()
    }
}

/// A figure of the period, and its curve.
pub(super) struct Measure {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    color: &'static str,
    is_delay: bool,
    daily: fn(&DailySeries) -> Vec<Option<f64>>,
    /// The period, and the one before.
    now: fn(&Stats) -> (Option<f64>, Option<f64>),
    hint: fn(&Stats) -> Option<String>,
    written: fn(Option<f64>) -> String,
}

impl Measure {
    pub(super) const ALL: [Self; 5] = [
        Self {
            id: "created",
            label: "th_kpi_created",
            color: "var(--series-1)",
            is_delay: false,
            daily: |series| series.created.iter().copied().map(Some).collect(),
            now: |stats| (Some(stats.volume.created), Some(stats.previous.created)),
            hint: |_| None,
            written: |count| number(count.unwrap_or_default().round() as i64),
        },
        Self {
            id: "closed",
            label: "th_legend_closed",
            color: "var(--series-2)",
            is_delay: false,
            daily: |series| series.closed.iter().copied().map(Some).collect(),
            now: |stats| (Some(stats.volume.closed), Some(stats.previous.closed)),
            hint: |_| None,
            written: |count| number(count.unwrap_or_default().round() as i64),
        },
        Self {
            id: "firstResponse",
            label: "th_kpi_first_response",
            color: "var(--series-3)",
            is_delay: true,
            daily: |series| series.first_response.clone(),
            now: |stats| {
                (
                    stats.first_response.median,
                    stats.previous.first_response_median,
                )
            },
            hint: |stats| ninetieth_percentile_text(&stats.first_response),
            written: in_minutes,
        },
        Self {
            id: "resolution",
            label: "th_kpi_resolution",
            color: "var(--series-4)",
            is_delay: true,
            daily: |series| series.resolution.clone(),
            now: |stats| (stats.resolution.median, stats.previous.resolution_median),
            hint: |stats| ninetieth_percentile_text(&stats.resolution),
            written: in_minutes,
        },
        Self {
            id: "satisfaction",
            label: "th_kpi_csat",
            color: "var(--series-5)",
            is_delay: false,
            daily: |series| series.satisfaction.clone(),
            now: |stats| (stats.satisfaction.average, stats.previous.satisfaction),
            hint: |stats| {
                let count = stats.satisfaction.count.to_string();
                Some(text_with("th_kpi_csat_count", &[("count", &count)]))
            },
            written: rating,
        },
    ];

    /// The one called `id`, else the tickets created.
    pub(super) fn called(id: &str) -> &'static Self {
        const MEASURES: &[Measure] = &Measure::ALL;
        MEASURES
            .iter()
            .find(|measure| measure.id == id)
            .unwrap_or(&MEASURES[0])
    }
}
