//! How a day of a server is scored: five parts, each the average of what
//! could be measured. What doesn't exist (no ticket, no voice) isn't scored,
//! and the weights left are shared out again.
//!
//! As the bot's `pulseScoring.ts`, which scores every server at night with
//! the same marks: both must change together, with `MODEL_VERSION`.
use runique::prelude::*;

use crate::guild::analytics::{median, rounded};

pub(super) const MODEL_VERSION: i32 = 2;

/// What a day held.
#[derive(Clone, Copy, Default)]
pub(super) struct Day {
    /// Without the bots, which neither talk nor leave.
    pub humans: f64,
    pub total_members: i32,
    pub messages: i32,
    pub voice_minutes: i32,
    /// Those who wrote.
    pub active: i32,
    /// Those who went in a voice channel.
    pub active_in_voice: i32,
    pub joined: i32,
    pub left: i32,
    pub sanctions: i32,
}

/// What a day of the server usually holds: the middle ones.
#[derive(Clone, Copy)]
pub(super) struct Habit {
    pub messages_per_human: f64,
    pub voice_per_human: f64,
    pub participation: f64,
    /// The days it comes from.
    pub days: usize,
}

/// Arrivals and departures of the week the day ends.
pub(super) struct Week {
    pub joined: i32,
    pub left: i32,
    pub days: usize,
}

/// All a score is made from.
pub(super) struct Measures {
    pub day: Day,
    pub habit: Option<Habit>,
    /// The same from the same days of the week only.
    pub weekday_habit: Option<Habit>,
    pub week: Option<Week>,
    pub tickets_open: i64,
    pub tickets_resolved: i64,
    pub channels_healthy: i64,
    pub channels_unhealthy: i64,
    /// Those active on the day, and over the month it ends.
    pub active_on_day: i64,
    pub active_over_month: i64,
    /// The questions answered, those answered within a quarter of an hour,
    /// and those left alone.
    pub answered: i64,
    pub answered_fast: i64,
    pub unanswered: i64,
    /// The messages Aegis read, and those it found toxic.
    pub analyzed: i64,
    pub toxic: i64,
}

impl Measures {
    pub fn questions(&self) -> i64 {
        self.answered + self.unanswered
    }

    /// The share of toxic messages, from enough of them.
    pub fn toxicity(&self) -> Option<f64> {
        (self.analyzed >= FEWEST_ANALYZED).then(|| self.toxic as f64 / self.analyzed as f64)
    }
}

/// The five parts of the score, in the order of the page.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Dimension {
    Activity,
    Engagement,
    Growth,
    Moderation,
    Health,
}

impl Dimension {
    /// What the part weighs in the score; the five make 1.
    fn weight(self) -> f64 {
        match self {
            Self::Activity | Self::Engagement => 0.25,
            Self::Growth => 0.2,
            Self::Moderation | Self::Health => 0.15,
        }
    }

    /// The part on a server without anyone.
    fn of_nobody(self) -> f64 {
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
pub(super) struct Factor {
    key: &'static str,
    dimension: Dimension,
    /// From 0 to 100.
    score: f64,
    /// Its share of the part.
    weight: f64,
    /// The points it gives to the whole score, or takes, against a 50.
    impact: f64,
    value: f64,
    /// What is usual, on the scale of `value`.
    reference: Option<f64>,
    /// `server`: the habit of this one; `typical`: a mark for its size.
    reference_kind: &'static str,
}

/// From 0 to 100.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Scores {
    pub score: i32,
    pub activity_score: i32,
    pub moderation_score: i32,
    pub growth_score: i32,
    pub engagement_score: i32,
    pub health_score: i32,
}

pub(super) struct Verdict {
    pub scores: Scores,
    pub factors: Vec<Factor>,
    /// How sure it is, out of 100.
    pub confidence: i32,
}

// What is worth 50 on a server of a hundred humans.
const MESSAGES_PER_HUMAN: f64 = 0.8;
const VOICE_PER_HUMAN: f64 = 4.0;
const PARTICIPATION: f64 = 0.12;
const VOICE_PARTICIPATION: f64 = 0.04;
const MESSAGES_PER_ACTIVE: f64 = 8.0;
const DAY_OVER_MONTH: f64 = 0.2;
const SANCTIONS_PER_ACTIVE: f64 = 0.08;
pub(super) const TOXICITY: f64 = 0.04;
const DEPARTURES: f64 = 0.01;
const TICKETS_PER_HUMAN: f64 = 0.03;

/// Added to those active: one sanction among five members isn't a rate.
const SANCTION_SMOOTHING: f64 = 20.0;

// Below, a rate tells nothing.
pub(super) const FEWEST_QUESTIONS: i64 = 10;
const FEWEST_ANALYZED: i64 = 20;
const FEWEST_OVER_MONTH: i64 = 10;

/// A part where nothing could be measured: neither blamed nor praised.
const NOTHING_TO_JUDGE: f64 = 75.0;
const EVERY_FACTOR: f64 = 14.0;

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

fn whole_score(score: f64) -> i32 {
    if score.is_finite() {
        rounded(score).clamp(0.0, 100.0) as i32
    } else {
        0
    }
}

/// Something measured, before the part shares its weights out.
struct Raw {
    key: &'static str,
    weight: f64,
    value: f64,
    score: f64,
    reference: Option<f64>,
    reference_kind: &'static str,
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

fn activity(measures: &Measures) -> Vec<Raw> {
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

fn engagement(measures: &Measures) -> Vec<Raw> {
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

fn growth(measures: &Measures) -> Vec<Raw> {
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

fn moderation(measures: &Measures) -> Vec<Raw> {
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

fn health(measures: &Measures) -> Vec<Raw> {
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

/// The part made of `found`; `nothing` when it is empty.
fn combined(dimension: Dimension, found: Vec<Raw>, nothing: f64) -> (f64, Vec<Factor>) {
    let whole: f64 = found.iter().map(|raw| raw.weight).sum();
    if whole <= 0.0 {
        return (nothing, Vec::new());
    }
    let mut score = 0.0;
    let factors = found
        .into_iter()
        .map(|raw| {
            let weight = raw.weight / whole;
            let exact = if raw.score.is_finite() {
                raw.score.clamp(0.0, 100.0)
            } else {
                0.0
            };
            score += rounded(exact) * weight;
            let impact = (exact - 50.0) * weight * dimension.weight();
            Factor {
                key: raw.key,
                dimension,
                score: rounded(exact),
                weight: rounded(weight * 1000.0) / 1000.0,
                impact: rounded(impact * 10.0) / 10.0,
                value: raw.value,
                reference: raw.reference,
                reference_kind: raw.reference_kind,
            }
        })
        .collect();
    (score, factors)
}

pub(super) fn judge(measures: &Measures) -> Verdict {
    use Dimension::{Activity, Engagement, Growth, Health, Moderation};

    let part = |dimension: Dimension| {
        if measures.day.humans <= 0.0 {
            return (dimension.of_nobody(), Vec::new());
        }
        match dimension {
            Activity => combined(dimension, activity(measures), 0.0),
            Engagement => combined(dimension, engagement(measures), 0.0),
            Growth => combined(dimension, growth(measures), 50.0),
            Moderation => combined(dimension, moderation(measures), NOTHING_TO_JUDGE),
            Health => combined(dimension, health(measures), NOTHING_TO_JUDGE),
        }
    };
    let mut score = 0.0;
    let mut factors = Vec::new();
    let [activity, engagement, growth, moderation, health] =
        [Activity, Engagement, Growth, Moderation, Health].map(|dimension| {
            let (of_part, its_factors) = part(dimension);
            score += of_part * dimension.weight();
            factors.extend(its_factors);
            whole_score(of_part)
        });
    Verdict {
        scores: Scores {
            score: whole_score(score),
            activity_score: activity,
            moderation_score: moderation,
            growth_score: growth,
            engagement_score: engagement,
            health_score: health,
        },
        confidence: confidence(measures, factors.len()),
        factors,
    }
}

/// Four members and no past don't tell as much as three hundred and a month.
fn confidence(measures: &Measures, factors: usize) -> i32 {
    let humans = measures.day.humans;
    if humans <= 0.0 {
        return 0;
    }
    let volume = (f64::from(measures.day.active) / 25.0).min(1.0);
    let days = measures.habit.map_or(0, |habit| habit.days);
    let past = (days as f64 / 21.0).min(1.0);
    let size = (humans / 50.0).min(1.0);
    let covered = (factors as f64 / (EVERY_FACTOR * 0.6)).min(1.0);
    whole_score(100.0 * (0.4 * volume + 0.3 * past + 0.15 * size + 0.15 * covered))
}

/// Whether the day is above or below the usual score, the middle one of the
/// `previous` days, and by how much.
pub(super) fn trend(score: i32, previous: &[i32]) -> (&'static str, i32) {
    /// Below, nothing really moved.
    const STEADY: i32 = 3;

    let previous = previous.iter().take(7).copied().map(f64::from).collect();
    let Some(usual) = median(previous) else {
        return ("STABLE", 0);
    };
    let moved = rounded(f64::from(score) - usual) as i32;
    let trend = if moved > STEADY {
        "UP"
    } else if moved < -STEADY {
        "DOWN"
    } else {
        "STABLE"
    };
    (trend, moved)
}
