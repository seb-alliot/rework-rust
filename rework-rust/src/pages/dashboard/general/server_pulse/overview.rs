//! The score of the last full day, why it is there, how it moved, and what the
//! day was made of.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{Alert, Alerting, Metrics, Point, Pulse, Scores, Snapshot},
    reasons::{Advice, DIMENSIONS, Reason, said},
};
use crate::guild::analytics;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series, moving_average},
    form_choices::{self, Choice},
    measures::{Change, Figure, MetricTab, Score},
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{about_minutes, change_in, decimal, number, short_day, text, text_with},
};

/// The score itself, among the metrics of the history.
const WHOLE: &str = "score";
/// Under it, a factor explains nothing.
const LEAST_IMPACT: f64 = 0.5;
const MOST_REASONS: usize = 4;
const DAYS_PER_WEEK: usize = 7;
/// The days of the small curves.
const RECENT: usize = 14;
/// From this many days on, the curve comes with its average.
const ENOUGH_TO_SMOOTH: usize = 10;
/// In percent, against the week before.
const DROPS: [&str; 3] = ["10", "15", "25"];
const USUAL_DROP: &str = "15";

#[derive(Serialize)]
pub struct Overview {
    day: DayScore,
    /// Empty before the bot worked them out.
    lifting: Vec<Reason>,
    dragging: Vec<Reason>,
    has_reasons: bool,
    /// `None` with a single day.
    history: Option<History>,
    advice: Vec<Advice>,
}

#[derive(Serialize)]
struct DayScore {
    score: Score,
    aria: String,
    verdict: String,
    trend: String,
    trend_icon: &'static str,
    trend_tone: &'static str,
    date: String,
    confidence: Option<String>,
    rank: Option<Rank>,
    today: Option<Score>,
}

/// Among the servers of the same size.
#[derive(Serialize)]
struct Rank {
    text: String,
    hint: String,
    percent: f64,
}

#[derive(Serialize)]
struct History {
    metrics: Vec<MetricTab>,
    chart: Chart,
    day: Day,
}

#[derive(Serialize)]
struct Day {
    title: String,
    scores: String,
    figures: Vec<Figure>,
    alerts: Vec<String>,
}

/// The last days, the last full one included.
pub fn points_of(pulse: &Pulse) -> Vec<Point> {
    let current = &pulse.current;
    let mut points: Vec<Point> = pulse
        .history
        .iter()
        .filter(|point| point.date_key != current.date_key)
        .map(Point::copied)
        .collect();
    // An older day than the history's last one isn't added to its end.
    let is_last = points
        .last()
        .is_none_or(|last| last.date_key < current.date_key);
    if !is_last {
        return pulse.history.iter().map(Point::copied).collect();
    }
    points.push(Point {
        date_key: current.date_key.clone(),
        scores: current.scores,
        metrics: pulse.metrics,
        alerts: Some(current.alerts.clone()),
    });
    points
}

impl Point {
    fn copied(&self) -> Self {
        Self {
            date_key: self.date_key.clone(),
            scores: self.scores,
            metrics: self.metrics,
            alerts: self.alerts.clone(),
        }
    }

    fn alerts(&self) -> &[Alert] {
        self.alerts.as_deref().unwrap_or_default()
    }
}

impl Overview {
    /// `metric` and `day`: what the address asks for.
    pub fn of(pulse: &Pulse, guild_id: &str, metric: Option<&str>, day: Option<&str>) -> Self {
        let mut factors: Vec<_> = pulse.current.factors.iter().flatten().collect();
        factors.sort_by(|one, other| other.impact.total_cmp(&one.impact));
        let reasons = |wanted: &dyn Fn(f64) -> bool, from_worst: bool| -> Vec<Reason> {
            let mut kept: Vec<_> = factors
                .iter()
                .filter(|factor| wanted(factor.impact))
                .collect();
            if from_worst {
                kept.reverse();
            }
            kept.into_iter()
                .take(MOST_REASONS)
                .map(|factor| Reason::of(factor, guild_id))
                .collect()
        };
        let points = points_of(pulse);
        Self {
            day: DayScore::of(pulse),
            lifting: reasons(&|impact| impact >= LEAST_IMPACT, false),
            dragging: reasons(&|impact| impact <= -LEAST_IMPACT, true),
            has_reasons: !factors.is_empty(),
            history: (points.len() > 1).then(|| History::of(&points, guild_id, metric, day)),
            advice: bump_of(pulse)
                .into_iter()
                .chain(
                    pulse
                        .current
                        .alerts
                        .iter()
                        .map(|alert| Advice::of(alert, guild_id)),
                )
                .collect(),
        }
    }
}

impl DayScore {
    fn of(pulse: &Pulse) -> Self {
        let Snapshot {
            date_key,
            scores,
            trend,
            trend_delta,
            confidence,
            ..
        } = &pulse.current;
        let score = Score::of(scores.score.round() as i64);
        let (trend_icon, trend_tone) = match trend.as_str() {
            "UP" => ("trending-up", "success"),
            "DOWN" => ("trending-down", "danger"),
            _ => ("minus", "neutral"),
        };
        Self {
            aria: text_with("pulse_score_aria", &[("score", &score.value.to_string())]),
            verdict: text(match score.value {
                80.. => "pulse_score_excellent",
                60.. => "pulse_score_good",
                40.. => "pulse_score_average",
                20.. => "pulse_score_weak",
                _ => "pulse_score_critical",
            }),
            score,
            trend: if *trend_delta == 0.0 {
                text("pulse_stable")
            } else {
                let delta = change_in(*trend_delta, "anx_unit_points", "value");
                text_with("pulse_trend_vs_week", &[("delta", &delta)])
            },
            trend_icon,
            trend_tone,
            date: day_of(date_key),
            confidence: confidence.map(|confidence| {
                text(if confidence >= 70.0 {
                    "pulse_confidence_high"
                } else if confidence >= 40.0 {
                    "pulse_confidence_medium"
                } else {
                    "pulse_confidence_low_label"
                })
            }),
            rank: pulse.benchmark.as_ref().map(|rank| Rank {
                text: text_with(
                    "pulse_benchmark",
                    &[
                        ("pct", &decimal(rank.percentile, 0)),
                        ("min", &number(rank.min_members)),
                        ("max", &number(rank.max_members)),
                    ],
                ),
                hint: text_with("pulse_benchmark_hint", &[("peers", &number(rank.peers))]),
                percent: rank.percentile.clamp(0.0, 100.0),
            }),
            today: pulse
                .today
                .as_ref()
                .map(|today| Score::of(today.scores.score.round() as i64)),
        }
    }
}

fn day_of(date_key: &str) -> String {
    text_with("pulse_day_of", &[("date", &short_day(date_key))])
}

/// When the server may be bumped again.
fn bump_of(pulse: &Pulse) -> Option<Advice> {
    let bump = pulse.bump_status.as_ref()?;
    let provider = ("provider", bump.provider_label.as_str());
    let minutes = (bump.next_bump_at - Utc::now()).num_minutes().max(0);
    Some(Advice {
        level: if bump.overdue { "success" } else { "info" },
        text: if bump.overdue {
            text_with("pulse_bump_available", &[provider])
        } else {
            text_with(
                "pulse_bump_next_in",
                &[provider, ("minutes", &number(minutes))],
            )
        },
        href: None,
    })
}

/// The score, then its parts: what the history shows one at a time.
struct Measure {
    id: &'static str,
    label: String,
    color: &'static str,
    of: fn(&Scores) -> f64,
}

fn measures() -> Vec<Measure> {
    let whole = Measure {
        id: WHOLE,
        label: text("pulse_series_score"),
        color: "var(--series-1)",
        of: |scores| scores.score,
    };
    std::iter::once(whole)
        .chain(DIMENSIONS.iter().map(|dimension| Measure {
            id: dimension.id,
            label: text(dimension.label),
            color: dimension.color,
            of: dimension.of,
        }))
        .collect()
}

impl History {
    fn of(points: &[Point], guild_id: &str, metric: Option<&str>, day: Option<&str>) -> Self {
        let measures = measures();
        let last = points.len() - 1;
        let shown = measures
            .iter()
            .find(|measure| Some(measure.id) == metric)
            .unwrap_or(&measures[0]);
        let picked = points
            .iter()
            .position(|point| Some(point.date_key.as_str()) == day)
            .unwrap_or(last);
        let address = |metric: &str, day: &str| {
            let page = link_to(guild_id, "/pulse");
            format!("{page}?metric={metric}&day={day}#history")
        };
        let picked_day = &points[picked].date_key;
        let mut chart = curve_of(points, shown);
        for ((at, slot), point) in chart.slots.iter_mut().enumerate().zip(points) {
            slot.href = Some(address(shown.id, &point.date_key));
            slot.is_picked = at == picked && picked != last;
        }
        for (at, point) in points.iter().enumerate() {
            let alert = |wanted: &dyn Fn(&Alert) -> bool| {
                point.alerts().iter().find(|alert| wanted(alert)).map(said)
            };
            if let Some(said) = alert(&|alert| alert.severity == "danger") {
                chart.mark(at, "down", said);
            } else if let Some(said) = alert(&|alert| alert.code.as_deref() == Some("excellent")) {
                chart.mark(at, "up", said);
            }
        }
        Self {
            metrics: measures
                .iter()
                .map(|measure| {
                    let values: Vec<f64> = points
                        .iter()
                        .map(|point| (measure.of)(&point.scores))
                        .collect();
                    let recent = &values[values.len().saturating_sub(RECENT)..];
                    let week_ago = last.checked_sub(DAYS_PER_WEEK).map(|at| values[at]);
                    MetricTab {
                        change: week_ago.map(|before| Change::points(values[last] - before)),
                        href: address(measure.id, picked_day),
                        active: measure.id == shown.id,
                        ..MetricTab::new(
                            measure.label.clone(),
                            decimal(values[last], 0),
                            recent,
                            measure.color,
                        )
                    }
                })
                .collect(),
            chart,
            day: Day {
                title: day_of(picked_day),
                scores: measures
                    .iter()
                    .map(|measure| {
                        let score = decimal((measure.of)(&points[picked].scores), 0);
                        format!("{} {score}", measure.label)
                    })
                    .collect::<Vec<_>>()
                    .join(" · "),
                figures: figures_of(
                    &points[picked].metrics,
                    picked.checked_sub(1).map(|at| &points[at].metrics),
                    false,
                ),
                // Those of the last day are in the advice.
                alerts: if picked == last {
                    Vec::new()
                } else {
                    points[picked].alerts().iter().map(said).collect()
                },
            },
        }
    }
}

fn curve_of(points: &[Point], measure: &Measure) -> Chart {
    let values: Vec<f64> = points
        .iter()
        .map(|point| (measure.of)(&point.scores))
        .collect();
    let is_smoothed = values.len() >= ENOUGH_TO_SMOOTH;
    let mut series = vec![Series {
        label: measure.label.clone(),
        kind: if is_smoothed { Kind::Faded } else { Kind::Main },
        values: values.iter().copied().map(Some).collect(),
    }];
    if is_smoothed {
        series.push(Series {
            label: text("pulse_smoothed"),
            kind: Kind::Main,
            values: moving_average(&values, DAYS_PER_WEEK),
        });
    }
    Plot {
        color: measure.color,
        names: points
            .iter()
            .map(|point| short_day(&point.date_key))
            .collect(),
        series,
        range: None,
        has_bars: false,
        written: &|value| decimal(value, 0),
    }
    .draw()
}

/// What the day was made of, against the day before. `with_members`: the
/// active members out of them all.
pub fn figures_of(day: &Metrics, before: Option<&Metrics>, with_members: bool) -> Vec<Figure> {
    let count = |value| decimal(value, 0);
    let active = if with_members {
        format!(
            "{} / {}",
            count(day.active_members),
            count(day.total_members)
        )
    } else {
        count(day.active_members)
    };
    let tickets = day.tickets_resolved + day.tickets_open;
    vec![
        Figure::new("pulse_metric_messages", count(day.total_messages))
            .since(day.total_messages, before.map(|day| day.total_messages)),
        Figure::new("pulse_metric_voice", about_minutes(day.total_voice_minutes)).since(
            day.total_voice_minutes,
            before.map(|day| day.total_voice_minutes),
        ),
        Figure::new("pulse_metric_active", active)
            .since(day.active_members, before.map(|day| day.active_members)),
        Figure::new(
            "pulse_metric_flow",
            format!(
                "+{} / −{}",
                count(day.members_joined),
                count(day.members_left)
            ),
        ),
        Figure::new("pulse_metric_sanctions", count(day.sanctions_count)),
        Figure::new(
            "pulse_metric_tickets",
            format!("{} / {}", count(day.tickets_resolved), count(tickets)),
        ),
    ]
}

/// The card that warns when the score drops, through a rule of Analytics.
#[derive(Serialize)]
pub struct Watch {
    rules: Vec<WatchRule>,
    /// `None` for who can't add one.
    form: Option<WatchForm>,
    manage: String,
}

#[derive(Serialize)]
struct WatchRule {
    text: String,
    enabled: bool,
}

#[derive(Serialize)]
struct WatchForm {
    drops: Vec<Drop>,
    drop: &'static str,
    channels: Vec<Choice>,
    staff: Vec<Choice>,
    /// The fields of the rule that aren't asked.
    rule: String,
}

#[derive(Serialize)]
struct Drop {
    value: &'static str,
    label: String,
    icon: Option<&'static str>,
    title: Option<String>,
}

impl Watch {
    pub async fn read(visit: &Visit) -> Self {
        let form = async {
            if !visit.member.access.can_manage_settings() {
                return None;
            }
            let (channels, staff) = tokio::join!(
                form_choices::writable_channels(visit),
                form_choices::staff(visit)
            );
            Some(WatchForm::with(channels.unwrap_or_default(), staff))
        };
        let (alerting, form) = tokio::join!(
            read_answer::<Alerting>(analytics::alerts::read(
                visit.engine(),
                visit.member.clone()
            )),
            form
        );
        Self {
            rules: alerting
                .into_iter()
                .flat_map(|alerting| alerting.rules)
                .filter(|rule| rule.metric == "pulseScore")
                .map(|rule| WatchRule {
                    text: text_with(
                        "pulse_watch_rule",
                        &[("threshold", &decimal(rule.threshold, 1))],
                    ),
                    enabled: rule.enabled,
                })
                .collect(),
            form,
            manage: link_to(visit.guild_id(), "/analytics/alerts"),
        }
    }
}

impl WatchForm {
    fn with(channels: Vec<Choice>, staff: Vec<Choice>) -> Self {
        let rule = json!({
            "name": text("pulse_watch_rule_name"),
            "metric": "pulseScore",
            "condition": "drop_pct",
            "window": "day",
            "channelId": null,
            "enabled": true,
            "cooldownHours": 24,
        });
        Self {
            drops: DROPS
                .into_iter()
                .map(|value| Drop {
                    value,
                    label: format!("{value} %"),
                    icon: None,
                    title: None,
                })
                .collect(),
            drop: USUAL_DROP,
            channels,
            staff,
            rule: rule.to_string(),
        }
    }
}
