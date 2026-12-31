//! The five parts of the score, each from what could be measured.
use super::{
    factors::{Raw, falling, rising, size_factor},
    measured_day::{Measures, Week},
};
use base_writing::format::rounded;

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
