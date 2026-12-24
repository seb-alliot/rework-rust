//! The curve cut by channel or by category.
use runique::prelude::*;

use super::{
    day_labels::bucket_label,
    metrics::{SERIES, SERIES_NEUTRAL},
};
use crate::{
    answers::Breakdown,
    drawing::time_series::{Aggregate, Step, aggregate, bucket_days},
    tools::filters::ChartView,
};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Layer, stacked},
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Stack {
    is_unavailable: bool,
    is_empty: bool,
    chart: Option<Chart>,
}

impl Stack {
    pub(super) fn of(
        breakdown: Option<Breakdown>,
        step: Step,
        view: ChartView,
        format: fn(f64) -> String,
    ) -> Self {
        let Some(breakdown) = breakdown else {
            return Self {
                is_unavailable: false,
                is_empty: true,
                chart: None,
            };
        };
        if !breakdown.available {
            return Self {
                is_unavailable: true,
                is_empty: false,
                chart: None,
            };
        }
        let buckets = bucket_days(&breakdown.dates, step);
        let mut layers: Vec<Layer> = breakdown
            .groups
            .iter()
            .enumerate()
            .map(|(at, group)| Layer {
                label: match (&group.id, &group.name) {
                    (None, _) => text("anx_breakdown_no_category"),
                    (Some(_), Some(name)) if view == ChartView::StackChannel => format!("#{name}"),
                    (Some(_), Some(name)) => name.clone(),
                    (Some(_), None) => text("anx_channel_deleted"),
                },
                color: SERIES[at % SERIES.len()],
                values: aggregate(&group.values, &buckets, Aggregate::Sum),
            })
            .collect();
        if breakdown.other.iter().any(|value| *value > 0.0) {
            layers.push(Layer {
                label: text("anx_breakdown_other"),
                color: SERIES_NEUTRAL,
                values: aggregate(&breakdown.other, &buckets, Aggregate::Sum),
            });
        }
        if layers.is_empty() {
            return Self {
                is_unavailable: false,
                is_empty: true,
                chart: None,
            };
        }
        let names = buckets
            .iter()
            .map(|bucket| bucket_label(&bucket.key, step))
            .collect();
        Self {
            is_unavailable: false,
            is_empty: false,
            chart: Some(stacked(names, layers, &format)),
        }
    }
}
