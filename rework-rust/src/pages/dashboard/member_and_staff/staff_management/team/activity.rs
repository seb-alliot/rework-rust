//! Who slows down this week, and who goes on. Those who slow down come first.
use std::cmp::Reverse;

use runique::prelude::*;

use crate::staff_management::{
    Asked, Staff, Tab, address,
    answer::{Member, Metric},
    grades_and_poles::organisation::Organisation,
};
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use tools::{
    figures::measures::PageTab,
    writing::translated_texts::{decimal, number, percent, text, text_with},
};

/// Those named by the notice.
const MOST_NAMED: usize = 3;
/// In percent: a week better than the month, and a team that slows down.
const RISE: i64 = 10;
const TEAM_DROP: i64 = -20;

/// As `components/staff/activity.html` takes it.
#[derive(Serialize)]
pub struct Activity {
    alert: Option<Alert>,
    figures: Vec<Total>,
    bars: Vec<Bars>,
    sorts: Vec<PageTab>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Alert {
    title: String,
    text: String,
}

#[derive(Serialize)]
struct Total {
    label: String,
    value: String,
    suffix: &'static str,
    is_warning: bool,
}

/// The messages by day of a member, over the month and over the week.
#[derive(Serialize)]
struct Bars {
    name: String,
    month: Bar,
    week: Bar,
}

#[derive(Serialize)]
struct Bar {
    value: String,
    width: f64,
}

#[derive(Serialize)]
struct Row {
    member: ShownMember,
    grade: Option<ShownGrade>,
    score: i64,
    width: i64,
    month: String,
    week: String,
    trend: Trend,
}

#[derive(Serialize)]
struct ShownGrade {
    name: String,
    color: String,
}

#[derive(Serialize)]
struct Trend {
    label: String,
    tone: &'static str,
    icon: &'static str,
}

struct Followed<'a> {
    metric: &'a Metric,
    member: Option<&'a Member>,
    trend: Option<i64>,
}

impl Followed<'_> {
    /// Their id for who left the staff.
    fn name(&self) -> String {
        self.member
            .map_or_else(|| self.metric.staff_user_id.clone(), Member::name)
    }
}

/// `None` when the bot doesn't answer.
pub async fn load(
    visit: &Visit,
    staff: &Staff,
    files: &MemberFiles<'_>,
    asked: &Asked,
) -> Option<Activity> {
    let metrics = staff.metrics.as_deref()?;
    let organisation = Organisation::ask(visit).await;
    let mut followed: Vec<_> = metrics
        .iter()
        .map(|metric| Followed {
            metric,
            member: staff.member(&metric.staff_user_id),
            trend: trend_of(metric.avg7d, metric.avg30d),
        })
        .collect();
    let sort = ["score", "activity"]
        .into_iter()
        .find(|sort| asked.sort.as_deref() == Some(sort))
        .unwrap_or_default();
    let bars = bars_of(&followed);
    match sort {
        "score" => followed.sort_by_key(|one| Reverse(one.metric.progression_score)),
        "activity" => {
            followed.sort_by(|one, other| other.metric.avg30d.total_cmp(&one.metric.avg30d));
        }
        _ => followed.sort_by_key(|one| {
            (
                !one.metric.has_inactivity_alert,
                one.trend.unwrap_or_default(),
            )
        }),
    }
    let alerts: Vec<_> = followed
        .iter()
        .filter(|one| one.metric.has_inactivity_alert)
        .map(Followed::name)
        .collect();
    Some(Activity {
        figures: totals(&followed, alerts.len()),
        alert: (!alerts.is_empty()).then(|| Alert {
            title: text_with("sx_inactive_title", &[("n", &alerts.len().to_string())]),
            text: text_with(
                "sx_inactive_desc",
                &[("names", &alerts[..alerts.len().min(MOST_NAMED)].join(", "))],
            ),
        }),
        bars,
        sorts: [
            ("", "sx_sort_alerts"),
            ("score", "sx_sort_score"),
            ("activity", "sx_sort_activity"),
        ]
        .into_iter()
        .map(|(each, label)| PageTab {
            label: text(label),
            icon: "",
            href: address(visit.guild_id(), Tab::Leadership, &[("sort", each)]),
            active: each == sort,
        })
        .collect(),
        rows: followed
            .iter()
            .map(|one| Row {
                member: files.show(
                    &one.metric.staff_user_id,
                    Some(&one.name()),
                    one.member.and_then(|member| member.avatar_url.as_deref()),
                ),
                grade: one.member.map(|member| ShownGrade {
                    name: member.grade.clone(),
                    color: organisation.color_of(&member.grade),
                }),
                score: one.metric.progression_score,
                width: one.metric.progression_score.min(100),
                month: decimal(one.metric.avg30d, 1),
                week: decimal(one.metric.avg7d, 1),
                trend: Trend::of(one),
            })
            .collect(),
    })
}

/// How far the week is from the month, in percent.
pub fn trend_of(week: f64, month: f64) -> Option<i64> {
    (month != 0.0).then(|| ((week - month) / month * 100.0).round() as i64)
}

/// `+12 %`.
pub fn signed_percent(value: i64) -> String {
    let sign = if value > 0 { "+" } else { "" };
    format!("{sign}{}", percent(value as f64, 0))
}

fn bars_of(followed: &[Followed]) -> Vec<Bars> {
    let most = followed
        .iter()
        .flat_map(|one| [one.metric.avg7d, one.metric.avg30d])
        .fold(0.0, f64::max);
    let bar = |value: f64| Bar {
        value: decimal(value, 1),
        width: if most > 0.0 {
            value / most * 100.0
        } else {
            0.0
        },
    };
    followed
        .iter()
        .map(|one| Bars {
            name: one.name(),
            month: bar(one.metric.avg30d),
            week: bar(one.metric.avg7d),
        })
        .collect()
}

fn totals(followed: &[Followed], alerts: usize) -> Vec<Total> {
    let sum = |of: fn(&Metric) -> f64| -> f64 { followed.iter().map(|one| of(one.metric)).sum() };
    let team = trend_of(sum(|metric| metric.avg7d), sum(|metric| metric.avg30d));
    let score = match followed.len() {
        0 => 0.0,
        count => sum(|metric| metric.progression_score as f64) / count as f64,
    };
    let total = |label: &str, value, suffix, is_warning| Total {
        label: text(label),
        value,
        suffix,
        is_warning,
    };
    vec![
        total("sx_avg_score", number(score.round() as i64), "/100", false),
        total(
            "sx_week_vs_month",
            team.map_or_else(|| "-".to_string(), signed_percent),
            "",
            team.is_some_and(|team| team < TEAM_DROP),
        ),
        total("sx_tracked", number(followed.len() as i64), "", false),
        total("sx_in_decline", number(alerts as i64), "", alerts > 0),
    ]
}

impl Trend {
    fn of(one: &Followed) -> Self {
        match one.trend {
            trend if one.metric.has_inactivity_alert => Self {
                label: trend.map_or_else(|| text("sm_inactivity_detected"), signed_percent),
                tone: "warning",
                icon: "trending-down",
            },
            Some(trend) if trend > RISE => Self {
                label: signed_percent(trend),
                tone: "success",
                icon: "trending-up",
            },
            _ => Self {
                label: text("sx_steady"),
                tone: "neutral",
                icon: "",
            },
        }
    }
}
