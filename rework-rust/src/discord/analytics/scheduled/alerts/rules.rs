//! What a rule watches, over which period, and when it is met.
use runique::{
    chrono::{TimeDelta, Timelike},
    prelude::*,
};

use super::readings::Reading;
use entities_measures::analytics_alert_rule::Model;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Messages,
    VoiceMinutes,
    ActiveMembers,
    Joins,
    Leaves,
    NetJoins,
    Sanctions,
    ChannelRate,
    UnansweredRate,
    PulseScore,
}

impl Metric {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "messages" => Self::Messages,
            "voiceMinutes" => Self::VoiceMinutes,
            "activeMembers" => Self::ActiveMembers,
            "joins" => Self::Joins,
            "leaves" => Self::Leaves,
            "netJoins" => Self::NetJoins,
            "sanctions" => Self::Sanctions,
            "channelRate" => Self::ChannelRate,
            "unansweredRate" => Self::UnansweredRate,
            "pulseScore" => Self::PulseScore,
            _ => return None,
        })
    }

    /// How long after a period its figures still move. What is counted is written every
    /// minute, and a question is only said to be left alone after six hours.
    pub fn settles_in(self) -> TimeDelta {
        match self {
            Self::ChannelRate => TimeDelta::zero(),
            Self::UnansweredRate => TimeDelta::minutes(6 * 60 + 10),
            _ => TimeDelta::minutes(2),
        }
    }

    /// Whether it can be weighed over that span: not all is counted by the hour.
    fn is_weighed_over(self, window: Window) -> bool {
        match self {
            Self::ChannelRate => window == Window::Hour,
            Self::Sanctions | Self::UnansweredRate | Self::PulseScore => window != Window::Hour,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Hour,
    Day,
    Week,
}

impl Window {
    fn named(name: &str) -> Option<Self> {
        match name {
            "hour" => Some(Self::Hour),
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Watched {
    pub metric: Metric,
    pub window: Window,
}

impl Watched {
    /// `None` for a rule that says nothing known.
    pub fn of(rule: &Model) -> Option<Self> {
        let metric = Metric::named(&rule.metric)?;
        let window = Window::named(&rule.window)?;
        let watched = Self { metric, window };
        metric.is_weighed_over(window).then_some(watched)
    }

    /// The last period over by then, as both bots write it: an hour or a day in UTC, or
    /// half an hour for the rhythm of a channel.
    pub fn period(self, at: NaiveDateTime) -> String {
        if self.metric == Metric::ChannelRate {
            let slot = at.and_utc().timestamp().div_euclid(30 * 60);
            return format!("live:{slot}");
        }
        match self.window {
            Window::Hour => {
                let (day, hour) = last_hour(at);
                format!("{day}T{hour:02}")
            }
            Window::Day => days_before(at, 1).to_string(),
            Window::Week => format!("{}:w", days_before(at, 1)),
        }
    }
}

/// The last hour over, and its day.
pub fn last_hour(at: NaiveDateTime) -> (NaiveDate, u32) {
    let hour = at - TimeDelta::hours(1);
    (hour.date(), hour.hour())
}

pub fn days_before(at: NaiveDateTime, days: i64) -> NaiveDate {
    at.date() - TimeDelta::days(days)
}

/// Whether the figure is one to warn of. Without anything usual, nothing went up or down.
pub fn is_met(rule: &Model, reading: &Reading) -> bool {
    let (value, threshold) = (reading.value, rule.threshold);
    let usual = reading.baseline.filter(|usual| *usual > 0.0);
    match rule.condition.as_str() {
        "above" => value > threshold,
        "below" => value < threshold,
        "drop_pct" => usual.is_some_and(|usual| (usual - value) / usual * 100.0 >= threshold),
        "rise_pct" => usual.is_some_and(|usual| (value - usual) / usual * 100.0 >= threshold),
        _ => false,
    }
}
