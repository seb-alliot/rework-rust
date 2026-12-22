//! The traffic of the site, as `SiteAnalyticsPanel.svelte` and
//! `SiteFunnelCard.svelte`: what the site brings to the server, views and
//! visitors by day against the period before, the most read pages, where the
//! visitors come from and on what.
use runique::prelude::Serialize;

use super::saved::{Funnel, Report};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    measures::{Change, MetricTab},
    page_links::query_of,
    translated_texts::{number, percent, short_day, text, text_with},
};

pub const PERIODS: [&str; 3] = ["7", "30", "90"];
const PERIOD_LABELS: [&str; 3] = ["ste_period_7", "ste_period_30", "ste_period_90"];
pub const DEFAULT_PERIOD: &str = "30";
const SERIES: [&str; 4] = [
    "var(--series-1)",
    "var(--series-2)",
    "var(--series-3)",
    "var(--series-4)",
];
/// A bar is never thinner: an empty step still shows.
const THINNEST_STEP: f64 = 1.5;

/// What the overview shows of the traffic.
#[derive(Serialize)]
pub struct Traffic {
    periods: Vec<Period>,
    funnel: FunnelCard,
    metrics: Vec<MetricTab>,
    chart: Chart,
    pages: Vec<Bar>,
    referrers: Vec<Bar>,
    devices: Vec<Bar>,
}

/// A link of `components/actions/filters.html`.
#[derive(Serialize)]
struct Period {
    label: String,
    href: String,
    active: bool,
}

/// As `components/site/funnel_card.html` takes it.
#[derive(Serialize)]
struct FunnelCard {
    /// Said when the arrivals can't be told from the site's invitation.
    notice: String,
    steps: Vec<Step>,
    sources: Vec<Bar>,
}

#[derive(Serialize)]
struct Step {
    label: String,
    count_label: String,
    /// Against the step before; empty for the first.
    rate_label: String,
    width: f64,
    color: &'static str,
    hint: String,
}

/// An item of `components/analytics/bar_list.html`.
#[derive(Serialize)]
struct Bar {
    label: String,
    sub: String,
    value_label: String,
    percent: f64,
    /// Its own color; empty for the color of its list.
    color: &'static str,
}

/// The traffic over `days`, the curve being of `metric`: `views` or `visitors`.
pub fn traffic(report: &Report, here: &str, days: &str, metric: &str) -> Traffic {
    let at = |days: &str, metric: &str| {
        let days = if days == DEFAULT_PERIOD { "" } else { days };
        let metric = if metric == "views" { "" } else { metric };
        format!("{here}{}", query_of(&[("days", days), ("metric", metric)]))
    };
    let views: Vec<f64> = report.daily.iter().map(|day| day.views as f64).collect();
    let visitors: Vec<f64> = report.daily.iter().map(|day| day.visitors as f64).collect();
    let tab = |name: &str, label: &str, now: i64, before: i64, recent: &[f64], color| {
        let mut tab = MetricTab::new(text(label), number(now), recent, color);
        // Nothing to compare with when the period before had none.
        tab.change = (before > 0).then(|| Change::since(now as f64, before as f64));
        tab.href = at(days, name);
        tab.active = name == metric;
        tab
    };
    let mut metrics = vec![
        tab(
            "views",
            "ste_views",
            report.totals.views,
            report.previous.views,
            &views,
            SERIES[0],
        ),
        tab(
            "visitors",
            "ste_visitors",
            report.totals.visitors,
            report.previous.visitors,
            &visitors,
            SERIES[1],
        ),
    ];
    metrics[1].hint = Some(text("ste_visitors_hint"));
    let (label, values, color) = if metric == "visitors" {
        ("ste_visitors", visitors, SERIES[1])
    } else {
        ("ste_views", views, SERIES[0])
    };
    let chart = Plot {
        color,
        names: report
            .daily
            .iter()
            .map(|day| short_day(&day.date))
            .collect(),
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values: values.into_iter().map(Some).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| number(value.round() as i64),
    }
    .draw();
    Traffic {
        periods: PERIODS
            .iter()
            .zip(PERIOD_LABELS)
            .map(|(each, label)| Period {
                label: text(label),
                href: at(each, metric),
                active: *each == days,
            })
            .collect(),
        funnel: funnel(&report.funnel),
        metrics,
        chart,
        pages: bars(report.pages.iter().map(|page| {
            let visitors = text_with("ste_visitors_count", &[("count", &number(page.visitors))]);
            (page.path.clone(), visitors, page.views)
        })),
        referrers: bars(report.referrers.iter().map(|referrer| {
            let label = if referrer.host == "direct" {
                text("ste_referrer_direct")
            } else {
                referrer.host.clone()
            };
            (label, String::new(), referrer.views)
        })),
        devices: bars(report.devices.iter().map(|device| {
            let label = match device.device.as_str() {
                "mobile" => text("ste_device_mobile"),
                "tablet" => text("ste_device_tablet"),
                "desktop" => text("ste_device_desktop"),
                other => other.to_string(),
            };
            (label, String::new(), device.views)
        })),
    }
}

/// Each step against the one before; the last against the arrivals old enough
/// to tell.
fn funnel(funnel: &Funnel) -> FunnelCard {
    let rate =
        |count: i64, base: i64| (base > 0).then(|| (count as f64 / base as f64 * 100.0).min(100.0));
    let clicks = text_with("ste_funnel_clicks", &[("count", &number(funnel.clicks))]);
    let eligible = text_with(
        "ste_funnel_eligible",
        &[("count", &number(funnel.eligible))],
    );
    let steps = [
        ("ste_funnel_visitors", funnel.visitors, None, String::new()),
        (
            "ste_funnel_clickers",
            funnel.clickers,
            rate(funnel.clickers, funnel.visitors),
            clicks,
        ),
        (
            "ste_funnel_arrivals",
            funnel.arrivals,
            rate(funnel.arrivals, funnel.clickers),
            String::new(),
        ),
        (
            "ste_funnel_retained",
            funnel.retained,
            rate(funnel.retained, funnel.eligible),
            eligible,
        ),
    ];
    FunnelCard {
        notice: if funnel.attributable {
            String::new()
        } else {
            text("ste_funnel_not_attributable")
        },
        steps: steps
            .into_iter()
            .enumerate()
            .map(|(at, (label, count, rate, hint))| Step {
                label: text(label),
                count_label: number(count),
                rate_label: match (at, rate) {
                    (0, _) => String::new(),
                    (_, Some(rate)) => percent(rate, 0),
                    (_, None) => "–".to_string(),
                },
                width: if at == 0 {
                    100.0
                } else {
                    rate.unwrap_or_default().max(THINNEST_STEP)
                },
                color: SERIES[at % SERIES.len()],
                hint,
            })
            .collect(),
        sources: bars(funnel.sources.iter().map(|source| {
            let label = match source.source.as_str() {
                "hero" => text("ste_join_source_hero"),
                "forum" => text("ste_join_source_forum"),
                "block" => text("ste_join_source_block"),
                "footer" => text("ste_join_source_footer"),
                "other" => text("ste_join_source_other"),
                unknown => unknown.to_string(),
            };
            (label, String::new(), source.clicks)
        }))
        .into_iter()
        .map(|bar| Bar {
            color: SERIES[1],
            ..bar
        })
        .collect(),
    }
}

/// Each bar against the longest.
fn bars(items: impl Iterator<Item = (String, String, i64)>) -> Vec<Bar> {
    let items: Vec<_> = items.collect();
    let highest = items.iter().map(|(.., value)| *value).max().unwrap_or(0);
    items
        .into_iter()
        .map(|(label, sub, value)| Bar {
            label,
            sub,
            value_label: number(value),
            percent: if highest > 0 {
                value as f64 / highest as f64 * 100.0
            } else {
                0.0
            },
            color: "",
        })
        .collect()
}
