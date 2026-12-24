//! The parts of the score, each from what could be measured.
use runique::prelude::*;

use super::{
    NOTHING_TO_JUDGE,
    measured_day::{Habit, Measures, Week},
};
use crate::rounded;

/// The five parts of the score, in the order of the page.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Dimension {
    Activity,
    Engagement,
    Growth,
    Moderation,
    Health,
}

impl Dimension {
    /// What the part weighs in the score; the five make 1.
    pub(super) fn weight(self) -> f64 {
        match self {
            Self::Activity | Self::Engagement => 0.25,
            Self::Growth => 0.2,
            Self::Moderation | Self::Health => 0.15,
        }
    }

    /// The part on a server without anyone.
    pub(super) fn of_nobody(self) -> f64 {
        match self {
            Self::Activity | Self::Engagement => 0.0,
            Self::Growth => 50.0,
            Self::Moderation | Self::Health => NOTHING_TO_JUDGE,
        }
    }
}

/// Something measured, why the score is what it is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Factor {
    pub(super) key: &'static str,
    pub(super) dimension: Dimension,
    /// From 0 to 100.
    pub(super) score: f64,
    /// Its share of the part.
    pub(super) weight: f64,
    /// The points it gives to the whole score, or takes, against a 50.
    pub(super) impact: f64,
    pub(super) value: f64,
    /// What is usual, on the scale of `value`.
    pub(super) reference: Option<f64>,
    /// `server`: the habit of this one; `typical`: a mark for its size.
    pub(super) reference_kind: &'static str,
}

// What is worth 50 on a server of a hundred humans.
const MESSAGES_PER_HUMAN: f64 = 0.8;

const VOICE_PER_HUMAN: f64 = 4.0;

const PARTICIPATION: f64 = 0.12;

const VOICE_PARTICIPATION: f64 = 0.04;

const MESSAGES_PER_ACTIVE: f64 = 8.0;

const DAY_OVER_MONTH: f64 = 0.2;

const SANCTIONS_PER_ACTIVE: f64 = 0.08;

pub(crate) const TOXICITY: f64 = 0.04;

const DEPARTURES: f64 = 0.01;

const TICKETS_PER_HUMAN: f64 = 0.03;

/// Added to those active: one sanction among five members isn't a rate.
const SANCTION_SMOOTHING: f64 = 20.0;

// Below, a rate tells nothing.
pub(crate) const FEWEST_QUESTIONS: i64 = 10;

pub(super) const FEWEST_ANALYZED: i64 = 20;

const FEWEST_OVER_MONTH: i64 = 10;

/// From 0 up to nearly 100, 50 for `half`: no step anywhere.
fn rising(value: f64, half: f64) -> f64 {
    if value > 0.0 && half > 0.0 {
        100.0 * value / (value + half)
    } else {
        0.0
    }
}

/// The same from 100 down, for what is better small.
fn falling(value: f64, half: f64) -> f64 {
    if value <= 0.0 {
        100.0
    } else if half <= 0.0 {
        0.0
    } else {
        100.0 * half / (value + half)
    }
}

/// The larger a server, the smaller the share of it that shows up.
fn size_factor(humans: f64) -> f64 {
    if humans > 0.0 {
        (humans / 100.0).powf(-0.3).clamp(0.35, 2.5)
    } else {
        1.0
    }
}

pub(super) fn whole_score(score: f64) -> i32 {
    if score.is_finite() {
        rounded(score).clamp(0.0, 100.0) as i32
    } else {
        0
    }
}

/// Something measured, before the part shares its weights out.
pub(super) struct Raw {
    pub(super) key: &'static str,
    pub(super) weight: f64,
    pub(super) value: f64,
    pub(super) score: f64,
    pub(super) reference: Option<f64>,
    pub(super) reference_kind: &'static str,
}

impl Raw {
    /// Against a mark every server has.
    fn typical(key: &'static str, weight: f64, value: f64, score: f64, mark: Option<f64>) -> Self {
        Self {
            key,
            weight,
            value,
            score,
            reference: mark,
            reference_kind: "typical",
        }
    }

    /// Against the mark `usual`, and more and more against the habit of the
    /// server as its days add up, up to half.
    fn against_habit(
        key: &'static str,
        weight: f64,
        value: f64,
        usual: f64,
        measures: &Measures,
        pick: fn(&Habit) -> f64,
    ) -> Self {
        let absolute = rising(value, usual);
        let share = measures
            .habit
            .filter(|habit| habit.days >= 7)
            .map_or(0.0, |habit| {
                (0.5 * ((habit.days as f64 - 6.0) / 14.0)).min(0.5)
            });
        // A Tuesday is judged against Tuesdays, once there are enough.
        let habit = measures
            .weekday_habit
            .filter(|habit| habit.days >= 3)
            .or(measures.habit)
            .map_or(0.0, |habit| pick(&habit));
        if share <= 0.0 || habit <= 0.0 {
            return Self::typical(key, weight, value, absolute, Some(usual));
        }
        let relative = rising(value / habit, 0.7);
        Self {
            key,
            weight,
            value,
            score: absolute * (1.0 - share) + relative * share,
            reference: Some(habit),
            reference_kind: "server",
        }
    }
}

/// Whether anybody ever talks there: a server without voice isn't blamed.
fn uses_voice(measures: &Measures) -> bool {
    measures.day.voice_minutes > 0
        || measures
            .habit
            .is_some_and(|habit| habit.days >= 7 && habit.voice_per_human > 0.0)
}

pub(super) fn activity(measures: &Measures) -> Vec<Raw> {
    let day = &measures.day;
    let size = size_factor(day.humans);
    let mut found = vec![Raw::against_habit(
        "messages",
        0.65,
        f64::from(day.messages) / day.humans,
        MESSAGES_PER_HUMAN * size,
        measures,
        |habit| habit.messages_per_human,
    )];
    if uses_voice(measures) {
        found.push(Raw::against_habit(
            "voice",
            0.35,
            f64::from(day.voice_minutes) / day.humans,
            VOICE_PER_HUMAN * size,
            measures,
            |habit| habit.voice_per_human,
        ));
    }
    found
}

pub(super) fn engagement(measures: &Measures) -> Vec<Raw> {
    let day = &measures.day;
    let size = size_factor(day.humans);
    let mut found = vec![Raw::against_habit(
        "participation",
        0.35,
        f64::from(day.active) / day.humans,
        PARTICIPATION * size,
        measures,
        |habit| habit.participation,
    )];
    let mut add = |key, weight, value, usual| {
        let score = rising(value, usual);
        found.push(Raw::typical(key, weight, value, score, Some(usual)));
    };
    if uses_voice(measures) {
        let in_voice = f64::from(day.active_in_voice) / day.humans;
        add(
            "voiceParticipation",
            0.1,
            in_voice,
            VOICE_PARTICIPATION * size,
        );
    }
    if day.active > 0 {
        let depth = f64::from(day.messages) / f64::from(day.active);
        add("depth", 0.15, depth, MESSAGES_PER_ACTIVE);
    }
    if measures.active_over_month >= FEWEST_OVER_MONTH {
        let back = measures.active_on_day as f64 / measures.active_over_month as f64;
        add("stickiness", 0.2, back, DAY_OVER_MONTH);
    }
    if measures.questions() >= FEWEST_QUESTIONS {
        let answered = measures.answered as f64;
        let rate = answered / measures.questions() as f64;
        let fast = if measures.answered > 0 {
            measures.answered_fast as f64 / answered
        } else {
            0.0
        };
        // Being answered counts more than being answered fast.
        let score = 100.0 * (0.75 * rate + 0.25 * fast);
        found.push(Raw::typical("responses", 0.2, rate, score, None));
    }
    found
}

pub(super) fn growth(measures: &Measures) -> Vec<Raw> {
    let day = &measures.day;
    // One day alone jumps about: the week steadies it.
    let steadied = |of_day: i32, of_week: fn(&Week) -> i32| {
        let of_day = f64::from(of_day);
        match measures.week.as_ref().filter(|week| week.days >= 3) {
            Some(week) => 0.4 * of_day + 0.6 * (f64::from(of_week(week)) / week.days as f64),
            None => of_day,
        }
    };
    let joined = steadied(day.joined, |week| week.joined);
    let left = steadied(day.left, |week| week.left);
    let net = (joined - left) / day.humans;
    let departures = left / day.humans;
    vec![
        // One percent more a day is worth 92, one less 8.
        Raw::typical(
            "netGrowth",
            0.7,
            net,
            50.0 + 50.0 * (net * 125.0).tanh(),
            Some(0.0),
        ),
        // Arrivals can hide departures. Without any it is a neutral 50.
        Raw::typical(
            "churn",
            0.3,
            departures,
            50.0 - 50.0 * (departures / (departures + DEPARTURES)),
            Some(DEPARTURES),
        ),
    ]
}

pub(super) fn moderation(measures: &Measures) -> Vec<Raw> {
    let day = &measures.day;
    let mut found = Vec::new();
    if day.active > 0 || day.sanctions > 0 {
        let rate = f64::from(day.sanctions) / (f64::from(day.active) + SANCTION_SMOOTHING);
        let score = falling(rate, SANCTIONS_PER_ACTIVE);
        let mark = Some(SANCTIONS_PER_ACTIVE);
        found.push(Raw::typical("sanctions", 0.6, rate, score, mark));
    }
    if let Some(rate) = measures.toxicity() {
        let score = falling(rate, TOXICITY);
        found.push(Raw::typical("toxicity", 0.4, rate, score, Some(TOXICITY)));
    }
    found
}

pub(super) fn health(measures: &Measures) -> Vec<Raw> {
    let mut found = Vec::new();
    let channels = measures.channels_healthy + measures.channels_unhealthy;
    if channels > 0 {
        let share = measures.channels_healthy as f64 / channels as f64;
        found.push(Raw::typical("channels", 0.5, share, share * 100.0, None));
    }
    let open = measures.tickets_open as f64;
    let handled = measures.tickets_resolved as f64 + open;
    if handled > 0.0 {
        let humans = measures.day.humans;
        let rate = measures.tickets_resolved as f64 / handled;
        found.push(Raw::typical(
            "ticketResolution",
            0.25,
            rate,
            rate * 100.0,
            None,
        ));
        // Three tickets left don't weigh the same among a hundred members
        // and among ten thousand.
        found.push(Raw::typical(
            "ticketBacklog",
            0.25,
            open,
            falling(open / humans, TICKETS_PER_HUMAN),
            Some(rounded(TICKETS_PER_HUMAN * humans)),
        ));
    }
    found
}
