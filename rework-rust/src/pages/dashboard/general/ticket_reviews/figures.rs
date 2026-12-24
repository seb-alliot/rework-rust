//! The figures of the reviews: the shares, the curve, each member of the staff.
use runique::prelude::*;

use super::{
    HIGHEST,
    asked::{Links, Period},
    bot_answers::{Share, StaffTotals, Trend},
    feed::{name_of, name_of_rating},
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, MetricTab},
    },
    writing::translated_texts::{decimal, number, percent, short_day, text, text_with},
};

/// A rating written, its place out of 100 and its color.
#[derive(Serialize)]
pub(super) struct Rated {
    value: String,
    percent: f64,
    tone: &'static str,
}

/// How many gave a rating; picking it filters the reviews.
#[derive(Serialize)]
pub(super) struct ShareRow {
    label: String,
    pub(super) rating: i64,
    count: String,
    /// Against the most given one.
    percent: f64,
    tone: &'static str,
    href: String,
    active: bool,
}

#[derive(Serialize)]
pub(super) struct Evolution {
    metrics: Vec<MetricTab>,
    chart: Chart,
}

#[derive(Serialize)]
pub(super) struct StaffCard {
    name: String,
    /// Their file, in the tickets for who sees the members.
    pub(super) file: Option<String>,
    pub(super) avatar_url: Option<String>,
    detail: String,
    rated: Rated,
    link: String,
    href: String,
    active: bool,
}

impl Links<'_> {
    pub(super) fn shares(&self, distribution: &[Share]) -> Vec<ShareRow> {
        let most = distribution.iter().map(|share| share.count).max();
        let most = most.unwrap_or_default().max(1) as f64;
        distribution
            .iter()
            .map(|share| {
                let rating = share.rating.to_string();
                let active = self.asked.rating == rating;
                ShareRow {
                    label: name_of_rating(share.rating),
                    rating: share.rating,
                    count: number(share.count),
                    percent: share.count as f64 / most * 100.0,
                    tone: tone_of(share.rating as f64),
                    href: self.to_reviews(|asked| {
                        asked.rating = if active { String::new() } else { rating };
                    }),
                    active,
                }
            })
            .collect()
    }

    pub(super) fn evolution(&self, trend: &Trend, is_compared: bool) -> Evolution {
        let shown = Measure::called(&self.asked.metric);
        let label = text(shown.label);
        let mut series = vec![Series {
            label,
            kind: Kind::Main,
            values: trend
                .current
                .iter()
                .map(|day| (shown.drawn)(&day.period))
                .collect(),
        }];
        if is_compared {
            series.push(Series {
                label: text("th_previous_period"),
                kind: Kind::Previous,
                values: trend
                    .previous
                    .iter()
                    .take(trend.current.len())
                    .map(|day| (shown.drawn)(&day.period))
                    .collect(),
            });
        }
        Evolution {
            chart: Plot {
                color: shown.color,
                names: trend
                    .current
                    .iter()
                    .map(|day| short_day(&day.date))
                    .collect(),
                series,
                range: None,
                has_bars: !shown.is_average(),
                written: &|value| {
                    if shown.is_average() {
                        out_of_five(value)
                    } else {
                        decimal(value, 0)
                    }
                },
            }
            .draw(),
            metrics: Measure::ALL
                .iter()
                .map(|measure| {
                    let of = |period: &Period| (measure.summed)(period);
                    let (now, before) = (of(&trend.summary.current), of(&trend.summary.previous));
                    let recent: Vec<f64> = trend
                        .current
                        .iter()
                        .map(|day| (measure.drawn)(&day.period).unwrap_or_default())
                        .collect();
                    MetricTab {
                        change: now
                            .zip(before)
                            .filter(|_| is_compared)
                            .map(|(now, before)| Change::since(now, before)),
                        href: self.with(|asked| asked.metric = measure.id.to_string()),
                        active: measure.id == shown.id,
                        ..MetricTab::new(
                            text(measure.label),
                            now.map_or_else(|| "—".to_string(), measure.written),
                            &recent,
                            measure.color,
                        )
                    }
                })
                .collect(),
        }
    }

    pub(super) fn staff_card(&self, staff: StaffTotals) -> StaffCard {
        let active = self.asked.staff == staff.staff_id;
        let count = |name, count| text_with(name, &[("count", &number(count))]);
        StaffCard {
            name: name_of(staff.staff.as_ref(), &staff.staff_id),
            file: self.file_of(&staff.staff_id),
            avatar_url: staff.staff.and_then(|person| person.avatar_url),
            detail: format!(
                "{} · {}",
                count("e1_tickets_sat_reviews_count", staff.total_responses),
                count("e1_tickets_sat_comments_count", staff.comment_count)
            ),
            rated: Rated::of(staff.average_rating),
            link: text(if active {
                "tks2_staff_filter_off"
            } else {
                "tks2_see_reviews"
            }),
            href: self.to_reviews(|asked| {
                asked.staff = if active {
                    String::new()
                } else {
                    staff.staff_id
                };
            }),
            active,
        }
    }
}

/// A figure of the period, and its curve.
pub(super) struct Measure {
    pub(super) id: &'static str,
    label: &'static str,
    color: &'static str,
    drawn: fn(&Period) -> Option<f64>,
    summed: fn(&Period) -> Option<f64>,
    written: fn(f64) -> String,
}

impl Measure {
    pub(super) const ALL: [Self; 3] = [
        Self {
            id: "average",
            label: "tks2_avg",
            color: "var(--series-5)",
            drawn: |period| period.average,
            summed: |period| period.average,
            written: out_of_five,
        },
        Self {
            id: "count",
            label: "tks2_responses",
            color: "var(--series-1)",
            drawn: |period| Some(period.count),
            summed: |period| Some(period.count),
            written: |count| decimal(count, 0),
        },
        Self {
            id: "comments",
            label: "tks2_with_comment",
            color: "var(--series-3)",
            drawn: |period| Some(period.comments),
            // The share of the reviews that say something.
            summed: |period| (period.count > 0.0).then(|| period.comments / period.count * 100.0),
            written: |share| percent(share, 1),
        },
    ];

    /// The one called `id`, else the average.
    pub(super) fn called(id: &str) -> &'static Self {
        const MEASURES: &[Measure] = &Measure::ALL;
        MEASURES
            .iter()
            .find(|measure| measure.id == id)
            .unwrap_or(&MEASURES[0])
    }

    fn is_average(&self) -> bool {
        self.id == Self::ALL[0].id
    }
}

impl Rated {
    pub(super) fn of(rating: f64) -> Self {
        Self {
            value: decimal(rating, 1),
            percent: (rating / HIGHEST * 100.0).clamp(0.0, 100.0),
            tone: tone_of(rating),
        }
    }
}

/// `4,3/5`.
fn out_of_five(rating: f64) -> String {
    format!("{}/5", decimal(rating, 1))
}

pub(super) fn tone_of(rating: f64) -> &'static str {
    if rating >= 4.5 {
        "success"
    } else if rating >= 3.5 {
        "primary"
    } else if rating >= 2.5 {
        "warning"
    } else {
        "danger"
    }
}
