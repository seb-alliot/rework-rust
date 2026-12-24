//! What the bot answers about the two periods.
use runique::prelude::*;

/// What the bot answers to `/analytics/weekly-comparison`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) ranges: Ranges,
    pub(super) this_week: Totals,
    pub(super) last_week: Totals,
    pub(super) last_week_to_date: Totals,
    pub(super) active_members: Active,
    pub(super) daily: Vec<Daily>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Ranges {
    pub(super) current: CurrentRange,
    pub(super) previous: PreviousRange,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct CurrentRange {
    pub(super) start: String,
    pub(super) end: String,
    pub(super) elapsed_days: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct PreviousRange {
    pub(super) start: String,
    pub(super) end: String,
    pub(super) to_date_end: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    messages: f64,
    voice_minutes: f64,
    joins: f64,
    leaves: f64,
    sanctions: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Active {
    pub(super) current: f64,
    pub(super) previous_to_date: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Daily {
    pub(super) index: usize,
    pub(super) current: Option<Day>,
    pub(super) previous: Option<Day>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    messages: f64,
    voice_minutes: f64,
    joins: f64,
    leaves: f64,
    sanctions: f64,
    pub(super) active_members: f64,
}

impl Totals {
    pub(super) fn of(&self, metric: &str) -> f64 {
        match metric {
            "voiceMinutes" => self.voice_minutes,
            "joins" => self.joins,
            "leaves" => self.leaves,
            "sanctions" => self.sanctions,
            _ => self.messages,
        }
    }
}

impl Day {
    pub(super) fn of(&self, metric: &str) -> f64 {
        match metric {
            "activeMembers" => self.active_members,
            "voiceMinutes" => self.voice_minutes,
            "joins" => self.joins,
            "leaves" => self.leaves,
            "sanctions" => self.sanctions,
            _ => self.messages,
        }
    }
}
