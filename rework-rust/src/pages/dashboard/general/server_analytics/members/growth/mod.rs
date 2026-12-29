//! Growth: who came and left over the period, how long members stay, who
//! brings people in, where the applications stand, the last in and out. The
//! paid offers add where the arrivals come from and when members leave.
mod bot_answers;
mod insights;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use bot_answers::{Activity, Day, InsightsAnswer, Inviter, Kpis, Legacy, Recent, Totals};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics::activity::activity_by_day;
use guild_analytics::headcount::growth_sources;
use insights::{Insights, insights_shown};
use server_analytics_frame::{
    drawing::{
        chart_card::{SERIES, day_and_month, written_number},
        dates::instant,
        parts::{Bar, bars},
    },
    overview::{Ask, read_legacy_as},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::{Change, Figure},
    },
    writing::translated_texts::{number, percent, signed, text, text_with},
};

pub use insights::source_label;

/// The most inviters and members listed.
const MOST_LISTED: usize = 10;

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
        read_answer::<Activity>(async {
            activity_by_day::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&activity_path)?,
            )
            .await
        }),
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
    let trend = &legacy.daily_trend;
    let stages = &legacy.recruitment_pipeline;
    let counts: Vec<f64> = stages
        .iter()
        .map(|stage| stage.count.unwrap_or_default())
        .collect();
    let fallback = text("an_member_fallback");
    let recent = |list: &[Recent]| -> Vec<RecentShown> {
        list.iter()
            .take(MOST_LISTED)
            .map(|recent| recent_shown(recent, &fallback, members, zone))
            .collect()
    };
    LegacyShown {
        figures: legacy.totals.as_ref().map(figures).unwrap_or_default(),
        joins: bars_by_day(trend, "anx_growth_joined", SERIES[2], |day| {
            day.members_joined
        }),
        leaves: bars_by_day(trend, "anx_growth_left", SERIES[7], |day| day.members_left),
        inviters: inviters(&legacy.top_inviters, &fallback, members),
        pipeline: bars(
            stages
                .iter()
                .zip(&counts)
                .enumerate()
                .map(|(at, (stage, count))| Bar {
                    label: status_label(&stage.status),
                    value_label: written_number(*count),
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

fn figures(totals: &Totals) -> Vec<Figure> {
    let net = totals.net_growth.unwrap_or_default().round() as i64;
    let tenure = totals.avg_tenure_days.unwrap_or_default().round() as i64;
    vec![
        Figure::new(
            "anx_fact_retention",
            percent(totals.retention_rate.unwrap_or_default(), 0),
        )
        .hint(text("anx_growth_retention_hint")),
        Figure::new(
            "anx_fact_tenure",
            text_with("anx_fact_days", &[("count", &number(tenure))]),
        ),
        Figure::new(
            "anx_fact_inactive",
            written_number(totals.inactive_members.unwrap_or_default()),
        ),
        Figure::new("anx_growth_net", signed(net)).hint(text("anx_period_only_note")),
    ]
}

/// What `read` finds on each day, in bars. `None` without any day.
fn bars_by_day(
    days: &[Day],
    label: &str,
    color: &'static str,
    read: fn(&Day) -> Option<f64>,
) -> Option<Chart> {
    if days.is_empty() {
        return None;
    }
    let plot = Plot {
        color,
        names: days
            .iter()
            .map(|day| day_and_month(&day.date_key))
            .collect(),
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values: days
                .iter()
                .map(|day| Some(read(day).unwrap_or_default()))
                .collect(),
        }],
        range: None,
        has_bars: true,
        written: &written_number,
    };
    Some(plot.draw())
}

/// `fallback`: the name of a member the bot no longer knows.
fn inviters(top: &[Inviter], fallback: &str, members: &MemberFiles<'_>) -> Vec<InviterShown> {
    let listed = &top[..top.len().min(MOST_LISTED)];
    let most = listed
        .iter()
        .map(|inviter| inviter.count.unwrap_or_default())
        .fold(1.0, f64::max);
    listed
        .iter()
        .map(|inviter| {
            let count = inviter.count.unwrap_or_default();
            let label = inviter.tag.as_deref().unwrap_or(fallback);
            InviterShown {
                file: inviter
                    .inviter_id
                    .as_deref()
                    .and_then(|id| members.show(id, Some(label), None).file),
                label: label.to_string(),
                value_label: written_number(count),
                percent: (count / most * 100.0).max(1.5),
            }
        })
        .collect()
}

fn recent_shown(
    recent: &Recent,
    fallback: &str,
    members: &MemberFiles<'_>,
    zone: &Tz,
) -> RecentShown {
    let at = recent.date.as_deref().and_then(instant);
    RecentShown {
        member: members.show(
            &recent.user_id,
            Some(recent.name.as_deref().unwrap_or(fallback)),
            recent.avatar_url.as_deref(),
        ),
        date: at
            .map(|at| day_and_month(&at.with_timezone(zone).format("%Y-%m-%d").to_string()))
            .unwrap_or_default(),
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
