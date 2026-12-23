//! Growth: who came and left over the period, how long members stay, who
//! brings people in, where the applications stand, the last in and out. The
//! paid offers add where the arrivals come from and when members leave.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answers::Compared,
    chart_card::{SERIES, SERIES_NEUTRAL, day_and_month, relative_delta, written_number},
    dates::instant,
    overview::{Ask, read_legacy_as},
    parts::{Bar, bars},
};
use crate::guild::analytics::growth_sources;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Layer, Plot, Series, stacked},
    measures::{Change, Figure},
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{number, percent, signed, text, text_with},
};

/// The most inviters and members listed.
const MOST_LISTED: usize = 10;

/// What `/analytics/activity` says of the arrivals.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Activity {
    kpis: Option<Kpis>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Kpis {
    net_joins: Compared,
    joined: f64,
    left: f64,
    member_count: Option<i64>,
}

/// What the old `/analytics` says of the growth.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Legacy {
    totals: Option<Totals>,
    daily_trend: Vec<Day>,
    top_inviters: Vec<Inviter>,
    recruitment_pipeline: Vec<Stage>,
    recent_joins: Vec<Recent>,
    recent_leaves: Vec<Recent>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    retention_rate: Option<f64>,
    avg_tenure_days: Option<f64>,
    inactive_members: Option<f64>,
    net_growth: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    members_joined: Option<f64>,
    members_left: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Inviter {
    inviter_id: Option<String>,
    tag: Option<String>,
    count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Stage {
    status: String,
    count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Recent {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    date: Option<String>,
}

/// `/analytics/insights/growth`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct InsightsAnswer {
    departures: Departures,
    quick_leave: QuickLeave,
    sources: Sources,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Departures {
    total: f64,
    unknown_tenure: f64,
    by_tenure: Vec<Bucket>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bucket {
    key: String,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuickLeave {
    joined: f64,
    rate: Option<f64>,
    previous_rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Sources {
    dates: Vec<String>,
    groups: Vec<Source>,
    other: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Source {
    key: String,
    kind: String,
    label: Option<String>,
    values: Vec<f64>,
}

/// What `components/analytics/growth.html` shows.
#[derive(Serialize)]
pub struct Growth {
    /// Of the period: in, out, the balance, the members.
    figures: Vec<Figure>,
    legacy: Option<LegacyShown>,
    /// For the paid offers.
    insights: Option<Insights>,
    /// They were asked and the bot didn't answer.
    insights_failed: bool,
}

#[derive(Serialize)]
struct LegacyShown {
    figures: Vec<Figure>,
    joins: Option<Chart>,
    leaves: Option<Chart>,
    inviters: Vec<InviterShown>,
    pipeline: Vec<Bar>,
    recent_joins: Vec<RecentShown>,
    recent_leaves: Vec<RecentShown>,
}

/// An inviter and the length of their bar.
#[derive(Serialize)]
struct InviterShown {
    label: String,
    /// Their file, for who may see it.
    file: Option<String>,
    value_label: String,
    percent: f64,
}

#[derive(Serialize)]
struct RecentShown {
    member: ShownMember,
    date: String,
}

#[derive(Serialize)]
struct Insights {
    figures: Vec<Figure>,
    /// The arrivals of each day, piled up by source.
    sources: Option<Chart>,
    tenure: Vec<Tenure>,
    unknown_tenure: Option<String>,
}

#[derive(Serialize)]
struct Tenure {
    label: String,
    percent: f64,
    value: String,
}

/// `None` when the bot answered nothing at all.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>, is_free: bool) -> Option<Growth> {
    let settings = ask.settings;
    // Arrivals and departures are counted for the whole server: the period alone.
    let mut activity_path = format!("/analytics/activity?{}", settings.period_query());
    if settings.include_bots {
        activity_path.push_str("&includeBots=1");
    }
    let insights_path = format!("/analytics/insights/growth?{}", settings.period_query());
    let insights = async {
        if is_free {
            None
        } else {
            read_answer::<InsightsAnswer>(async {
                growth_sources::read(
                    ask.visit.engine(),
                    ask.visit.member.clone(),
                    query_in(&insights_path)?,
                )
                .await
            })
            .await
        }
    };
    let (activity, legacy, insights) = tokio::join!(
        ask.visit.ask_bot::<Activity>(&activity_path),
        read_legacy_as::<Legacy>(ask),
        insights,
    );
    if activity.is_none() && legacy.is_none() {
        return None;
    }
    Some(Growth {
        figures: activity
            .and_then(|activity| activity.kpis)
            .map(|kpis| period_figures(&kpis, ask))
            .unwrap_or_default(),
        legacy: legacy.map(|legacy| legacy_shown(&legacy, members, ask.zone)),
        insights_failed: !is_free && insights.is_none(),
        insights: insights.map(|answer| insights_shown(&answer, settings.compare)),
    })
}

fn period_figures(kpis: &Kpis, ask: &Ask<'_>) -> Vec<Figure> {
    let net = kpis.net_joins;
    let mut figures = vec![
        Figure::new("anx_growth_joined", written_number(kpis.joined)),
        Figure::new("anx_growth_left", written_number(kpis.left)),
        Figure::new("anx_kpi_net_joins", signed(net.value.round() as i64)).changed(
            ask.settings
                .compare
                .then(|| Change::absolute(net.value - net.previous)),
        ),
    ];
    if let Some(count) = kpis.member_count {
        let label = if ask.settings.include_bots {
            "anx_kpi_members_with_bots"
        } else {
            "anx_kpi_members"
        };
        figures.push(Figure::new(label, number(count)));
    }
    figures
}

fn legacy_shown(legacy: &Legacy, members: &MemberFiles<'_>, zone: &Tz) -> LegacyShown {
    let figures = legacy
        .totals
        .as_ref()
        .map(|totals| {
            let net = totals.net_growth.unwrap_or_default().round() as i64;
            vec![
                Figure::new(
                    "anx_fact_retention",
                    percent(totals.retention_rate.unwrap_or_default(), 0),
                )
                .hint(text("anx_growth_retention_hint")),
                Figure::new(
                    "anx_fact_tenure",
                    text_with(
                        "anx_fact_days",
                        &[(
                            "count",
                            &number(totals.avg_tenure_days.unwrap_or_default().round() as i64),
                        )],
                    ),
                ),
                Figure::new(
                    "anx_fact_inactive",
                    written_number(totals.inactive_members.unwrap_or_default()),
                ),
                Figure::new("anx_growth_net", signed(net)).hint(text("anx_period_only_note")),
            ]
        })
        .unwrap_or_default();
    let trend = &legacy.daily_trend;
    let bars_of = |label: &str, color: &'static str, read: fn(&Day) -> Option<f64>| {
        (!trend.is_empty()).then(|| {
            Plot {
                color,
                names: trend
                    .iter()
                    .map(|day| day_and_month(&day.date_key))
                    .collect(),
                series: vec![Series {
                    label: text(label),
                    kind: Kind::Main,
                    values: trend
                        .iter()
                        .map(|day| Some(read(day).unwrap_or_default()))
                        .collect(),
                }],
                range: None,
                has_bars: true,
                written: &written_number,
            }
            .draw()
        })
    };
    let listed: Vec<&Inviter> = legacy.top_inviters.iter().take(MOST_LISTED).collect();
    let most = listed
        .iter()
        .map(|inviter| inviter.count.unwrap_or_default())
        .fold(1.0, f64::max);
    let stages = &legacy.recruitment_pipeline;
    let counts: Vec<f64> = stages
        .iter()
        .map(|stage| stage.count.unwrap_or_default())
        .collect();
    let recent = |list: &[Recent]| -> Vec<RecentShown> {
        list.iter()
            .take(MOST_LISTED)
            .map(|recent| RecentShown {
                member: members.show(
                    &recent.user_id,
                    Some(
                        recent
                            .name
                            .clone()
                            .unwrap_or_else(|| text("an_member_fallback"))
                            .as_str(),
                    ),
                    recent.avatar_url.as_deref(),
                ),
                date: recent
                    .date
                    .as_deref()
                    .and_then(instant)
                    .map(|date| {
                        day_and_month(&date.with_timezone(zone).format("%Y-%m-%d").to_string())
                    })
                    .unwrap_or_default(),
            })
            .collect()
    };
    LegacyShown {
        figures,
        joins: bars_of("anx_growth_joined", SERIES[2], |day| day.members_joined),
        leaves: bars_of("anx_growth_left", SERIES[7], |day| day.members_left),
        inviters: listed
            .iter()
            .map(|inviter| {
                let count = inviter.count.unwrap_or_default();
                let label = inviter
                    .tag
                    .clone()
                    .unwrap_or_else(|| text("an_member_fallback"));
                InviterShown {
                    file: inviter
                        .inviter_id
                        .as_deref()
                        .and_then(|id| members.show(id, Some(&label), None).file),
                    label,
                    value_label: written_number(count),
                    percent: (count / most * 100.0).max(1.5),
                }
            })
            .collect(),
        pipeline: bars(
            stages
                .iter()
                .enumerate()
                .map(|(at, stage)| Bar {
                    label: status_label(&stage.status),
                    value_label: written_number(stage.count.unwrap_or_default()),
                    color: Some(SERIES[at % SERIES.len()]),
                    ..Bar::default()
                })
                .collect(),
            &counts,
            None,
        ),
        recent_joins: recent(&legacy.recent_joins),
        recent_leaves: recent(&legacy.recent_leaves),
    }
}

/// The name of a step of the applications; the step itself when unknown.
fn status_label(status: &str) -> String {
    match status {
        "PENDING" => text("anx_recruit_pending"),
        "ORAL" => text("anx_recruit_oral"),
        "APPROVED" => text("anx_recruit_approved"),
        "REJECTED" => text("anx_recruit_rejected"),
        "AUTO_REJECTED" => text("anx_recruit_auto_rejected"),
        other => other.to_string(),
    }
}

/// How an invitation source is named: its label, its custom address, « unknown ».
pub fn source_label(kind: &str, label: Option<&str>, key: &str) -> String {
    match kind {
        "unknown" => text("anx_funnel_source_unknown"),
        "vanity" => text_with(
            "anx_funnel_source_vanity",
            &[("code", label.unwrap_or_default())],
        ),
        _ => label.unwrap_or(key).to_string(),
    }
}

fn insights_shown(answer: &InsightsAnswer, compare: bool) -> Insights {
    let quick = &answer.quick_leave;
    let quick_change = match (quick.rate, quick.previous_rate) {
        (Some(rate), Some(previous)) if compare && previous != 0.0 => {
            relative_delta(rate, previous).map(|delta| Change::percent(delta).inverted())
        }
        _ => None,
    };
    let sources = &answer.sources;
    let mut layers: Vec<Layer> = sources
        .groups
        .iter()
        .enumerate()
        .map(|(at, group)| Layer {
            label: source_label(&group.kind, group.label.as_deref(), &group.key),
            color: SERIES[at % SERIES.len()],
            values: group.values.clone(),
        })
        .collect();
    if sources.other.iter().any(|value| *value > 0.0) {
        layers.push(Layer {
            label: text("anx_breakdown_other"),
            color: SERIES_NEUTRAL,
            values: sources.other.clone(),
        });
    }
    let buckets = &answer.departures.by_tenure;
    let most = buckets
        .iter()
        .map(|bucket| bucket.count)
        .fold(1.0, f64::max);
    Insights {
        figures: vec![
            Figure::new("anx_funnel_joined", written_number(quick.joined)),
            Figure::new("anx_growth_left", written_number(answer.departures.total)),
            Figure::new(
                "anx_growth_quick_leave",
                quick
                    .rate
                    .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
            )
            .hint(text("anx_growth_quick_leave_hint"))
            .changed(quick_change),
        ],
        sources: (!layers.is_empty()).then(|| {
            stacked(
                sources
                    .dates
                    .iter()
                    .map(|date| day_and_month(date))
                    .collect(),
                layers,
                &written_number,
            )
        }),
        tenure: buckets
            .iter()
            .map(|bucket| Tenure {
                label: match bucket.key.as_str() {
                    "under1d" => text("anx_tenure_1d"),
                    "under7d" => text("anx_tenure_7d"),
                    "under30d" => text("anx_tenure_30d"),
                    "under180d" => text("anx_tenure_180d"),
                    "over180d" => text("anx_tenure_more"),
                    other => other.to_string(),
                },
                percent: (bucket.count / most * 100.0).max(1.0),
                value: written_number(bucket.count),
            })
            .collect(),
        unknown_tenure: (answer.departures.unknown_tenure > 0.0).then(|| {
            text_with(
                "anx_growth_tenure_unknown",
                &[("count", &written_number(answer.departures.unknown_tenure))],
            )
        }),
    }
}
