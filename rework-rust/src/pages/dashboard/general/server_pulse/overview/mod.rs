//! The score of the last full day, why it is there, how it moved, and what the
//! day was made of.
mod day_score;
mod history;
mod watch;

use runique::prelude::*;

use super::{
    answer::{Alert, Metrics, Point, Pulse},
    reasons::{Advice, Reason},
};
use day_score::{DayScore, LEAST_IMPACT, MOST_REASONS, bump_of};
use history::History;
use pages_core::dashboard::shared::{
    figures::measures::Figure,
    writing::translated_texts::{about_minutes, decimal, short_day, text_with},
};

pub use day_score::points_of;
pub use watch::Watch;

/// The score itself, among the metrics of the history.
const WHOLE: &str = "score";

const DAYS_PER_WEEK: usize = 7;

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

fn day_of(date_key: &str) -> String {
    text_with("pulse_day_of", &[("date", &short_day(date_key))])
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
