//! The settings in force: the period, the channels and the roles kept.
use chrono::NaiveDateTime;

use super::{
    USUAL_DAYS,
    asked::{Asked, ChartView, Period, filled, is_on},
    panels::{FIELD_TIME, PRESETS},
};
use crate::drawing::time_series::Step;
use pages_core::dashboard::shared::writing::translated_texts::text;

const DAY_SECONDS: f64 = 24.0 * 3600.0;

/// Another page than Analytics that holds a curve: its address, and what it
/// says already that isn't the curve's.
#[derive(Clone)]
pub(super) struct Place {
    pub(super) address: String,
    pub(super) kept: Vec<(&'static str, String)>,
}

/// What the page shows, read from its address.
#[derive(Clone)]
pub struct Settings {
    pub(super) guild_id: String,
    /// `None` in Analytics itself.
    pub(super) place: Option<Place>,
    pub period: Period,
    /// The bounds of a custom period, once applied.
    pub applied: Option<(String, String)>,
    pub compare: bool,
    pub channel: Option<String>,
    pub role: Option<String>,
    pub kind: Option<String>,
    pub tag: Option<String>,
    pub tenure: Option<String>,
    pub exclude_staff: bool,
    pub include_bots: bool,
    /// The most days the free plan reads.
    pub limit: Option<u32>,
    pub metric: Option<String>,
    pub step: Step,
    pub chart_view: ChartView,
    pub smooth: bool,
    pub forecast: bool,
    /// The ranking whose whole list is open; links leave it out.
    pub all: Option<String>,
}

impl Settings {
    pub fn of(asked: Asked, guild_id: &str, limit: Option<u32>) -> Self {
        let mut period = match asked.period.as_deref() {
            Some("custom") => Period::Custom,
            Some(days) => days
                .parse()
                .ok()
                .filter(|days| PRESETS.contains(days))
                .map_or(Period::Days(USUAL_DAYS), Period::Days),
            None => Period::Days(USUAL_DAYS),
        };
        let mut applied = match (filled(asked.from), filled(asked.to)) {
            (Some(from), Some(to)) if period == Period::Custom => Some((from, to)),
            _ => None,
        };
        if let Some(limit) = limit
            && match period {
                Period::Custom => true,
                Period::Days(days) => days > limit,
            }
        {
            period = Period::Days(limit);
            applied = None;
        }
        Self {
            guild_id: guild_id.to_string(),
            place: None,
            period,
            applied,
            compare: asked.compare.as_deref() != Some("0"),
            channel: filled(asked.channel),
            role: filled(asked.role),
            kind: filled(asked.kind),
            tag: filled(asked.tag),
            tenure: filled(asked.tenure),
            exclude_staff: is_on(asked.nostaff.as_ref()),
            include_bots: is_on(asked.bots.as_ref()),
            limit,
            metric: filled(asked.metric),
            step: Step::of(asked.step.as_deref()),
            chart_view: ChartView::of(asked.view.as_deref()),
            smooth: is_on(asked.smooth.as_ref()),
            forecast: is_on(asked.forecast.as_ref()),
            all: filled(asked.all),
        }
    }

    pub fn is_custom(&self) -> bool {
        self.applied.is_some()
    }

    /// The days covered, for what only takes a length.
    pub fn days(&self) -> u32 {
        if let Some((from, to)) = &self.applied {
            let read = |at: &str| NaiveDateTime::parse_from_str(at, FIELD_TIME).ok();
            if let (Some(from), Some(to)) = (read(from), read(to)) {
                let span = (to - from).num_seconds() as f64 / DAY_SECONDS;
                return (span.round() as i64 + 1).max(1) as u32;
            }
        }
        match self.period {
            Period::Days(days) => days,
            Period::Custom => USUAL_DAYS,
        }
    }

    /// The filters of a view that follows them all, the period apart.
    pub fn scope_count(&self) -> usize {
        [
            &self.channel,
            &self.role,
            &self.kind,
            &self.tag,
            &self.tenure,
        ]
        .iter()
        .filter(|value| value.is_some())
        .count()
            + usize::from(self.exclude_staff)
    }

    pub fn period_label(&self) -> String {
        match self.period {
            Period::Days(days) => text(period_text(days)),
            Period::Custom => text("an_period_custom"),
        }
    }
}

pub(super) fn period_text(days: u32) -> &'static str {
    match days {
        1 => "an_period_24h",
        7 => "an_period_7d",
        90 => "an_period_90d",
        365 => "an_period_365d",
        _ => "an_period_30d",
    }
}
