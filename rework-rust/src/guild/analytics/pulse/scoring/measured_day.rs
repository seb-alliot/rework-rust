//! What is measured of a day, of the usual days and of the week.
use super::factors::FEWEST_ANALYZED;

/// What a day held.
#[derive(Clone, Copy, Default)]
pub(crate) struct Day {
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
pub(crate) struct Habit {
    pub messages_per_human: f64,
    pub voice_per_human: f64,
    pub participation: f64,
    /// The days it comes from.
    pub days: usize,
}

/// Arrivals and departures of the week the day ends.
pub(crate) struct Week {
    pub joined: i32,
    pub left: i32,
    pub days: usize,
}

/// All a score is made from.
pub(crate) struct Measures {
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
