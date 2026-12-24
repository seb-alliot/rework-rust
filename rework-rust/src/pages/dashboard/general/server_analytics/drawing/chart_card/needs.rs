//! What a card has to ask the bot for before it is drawn.
use super::Card;
use crate::{drawing::time_series::Step, tools::filters::ChartView};

/// What the card reads only when asked for it.
pub struct Needs {
    pub hourly: bool,
    /// `messages` or `voice`, and `channel` or `category`.
    pub breakdown: Option<(&'static str, &'static str)>,
}

impl Card<'_> {
    pub fn needs(&self) -> Needs {
        let stacked = self.is_stacked();
        let days = self.settings.days();
        Needs {
            hourly: !stacked
                && self.hourly_possible
                && self.settings.step.resolved(days, true) == Step::Hour,
            breakdown: self
                .metric()
                .and_then(|metric| metric.breakdown)
                .filter(|_| stacked)
                .map(|kind| {
                    let dimension = if self.settings.chart_view == ChartView::StackCategory {
                        "category"
                    } else {
                        "channel"
                    };
                    (kind, dimension)
                }),
        }
    }
}
