//! The staff member's week against the one before, and their last days of
//! messages and voice.
use chrono_tz::Tz;
use runique::prelude::*;

use super::saved::{Activity, Scorecard};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Kind, Plot, Series},
    writing::translated_texts::{decimal, short_day, text, text_with},
};

/// What `components/profile/staff_activity.html` shows.
#[derive(Serialize)]
pub struct StaffActivity {
    /// `None` when the bot has no week to compare.
    week: Option<Week>,
    /// `None` without a day of activity.
    trend: Option<Chart>,
}

#[derive(Serialize)]
struct Week {
    /// How much the activity dropped, when it is a sign of exhaustion.
    drop: Option<String>,
    overall: String,
    /// What the ring fills, out of 100.
    overall_share: f64,
    parts: Vec<Part>,
    meetings: String,
    meetings_before: String,
}

/// A side of the work, scored out of 100.
#[derive(Serialize)]
struct Part {
    label: String,
    score: String,
    share: f64,
    tone: &'static str,
    now: String,
    before: String,
}

impl StaffActivity {
    pub fn of(scorecard: Option<&Scorecard>, activities: &[Activity], zone: &Tz) -> Self {
        Self {
            week: scorecard.map(week),
            trend: trend(activities, zone),
        }
    }
}

fn week(card: &Scorecard) -> Week {
    let this_week = |value: String| text_with("pf_this_week", &[("v", &value)]);
    let last_week = |value: String| text_with("pf_last_week", &[("v", &value)]);
    let counted = |name: &str, count: f64| text_with(name, &[("n", &count.to_string())]);
    let part = |label: String, score: f64, tone, now, before| Part {
        label,
        score: score.to_string(),
        share: score.clamp(0.0, 100.0),
        tone,
        now,
        before,
    };
    Week {
        drop: card
            .burnout_risk
            .then(|| card.activity_drop_percent.to_string()),
        overall: card.scores.overall.to_string(),
        overall_share: card.scores.overall.clamp(0.0, 100.0),
        parts: vec![
            part(
                "Messages".to_string(),
                card.scores.messages,
                "primary",
                this_week(format!("{} msg", card.message_count)),
                last_week(format!("{} msg", card.previous_message_count)),
            ),
            part(
                text("home_opt_voice"),
                card.scores.voice,
                "success",
                this_week(format!("{} min", card.voice_minutes)),
                last_week(format!("{} min", card.previous_voice_minutes)),
            ),
            part(
                text("home_mod_moderation_title"),
                card.scores.moderation,
                "warning",
                counted("pf_sanctions_count", card.sanctions_count),
                last_week(card.previous_sanctions_count.to_string()),
            ),
            part(
                "Support".to_string(),
                card.scores.support,
                "tertiary",
                counted("pf_tickets_closed", card.tickets_closed),
                last_week(card.previous_tickets_closed.to_string()),
            ),
        ],
        meetings: card.meetings_attended.to_string(),
        meetings_before: counted("pf_meetings_last_week", card.previous_meetings_attended),
    }
}

/// The days from the oldest to the latest: the bot gives them the other way.
fn trend(activities: &[Activity], zone: &Tz) -> Option<Chart> {
    if activities.is_empty() {
        return None;
    }
    let mut days: Vec<&Activity> = activities.iter().collect();
    days.sort_by_key(|day| day.activity_date);
    let values = |read: fn(&Activity) -> f64| -> Vec<Option<f64>> {
        days.iter().map(|day| Some(read(day))).collect()
    };
    let chart = Plot {
        color: "var(--primary-color)",
        names: days
            .iter()
            .map(|day| {
                let date = day.activity_date.with_timezone(zone);
                short_day(&date.format("%Y-%m-%d").to_string())
            })
            .collect(),
        series: vec![
            Series {
                label: "Messages".to_string(),
                kind: Kind::Main,
                values: values(|day| day.message_count),
            },
            // Drawn in its own color by `profile.css`.
            Series {
                label: text("pf_voice_min"),
                kind: Kind::Previous,
                values: values(|day| day.voice_minutes.unwrap_or(0.0)),
            },
        ],
        range: None,
        has_bars: false,
        written: &|value| decimal(value, 0),
    }
    .draw();
    Some(chart)
}
