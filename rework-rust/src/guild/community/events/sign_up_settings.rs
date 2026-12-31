//! The settings of an event to sign up to, kept in its `config`
//! (`packages/shared/src/customEvents.ts`).
use runique::prelude::serde_json::Value;

use base_writing::sent_values::number;
use entities_community_life::event::{EventStatus, Model};

const MOST_ENTRIES: f64 = 1000.0;
const LARGEST_TEAM: f64 = 10.0;
/// In minutes before the start.
const REMINDERS: [i64; 5] = [15, 30, 60, 180, 1440];

pub struct SignUpSettings {
    /// 0 for no limit. Teams are counted, when there are teams.
    pub most_entries: i64,
    /// The captain included; 1 for members alone.
    pub team_size: i64,
    /// How many minutes before the start; `None` without a reminder.
    pub reminder: Option<i64>,
}

impl SignUpSettings {
    pub fn of(config: Option<&Value>) -> Self {
        let field = |name: &str| number(config.and_then(|config| config.get(name)));
        let within = |name: &str, most: f64| {
            field(name).map_or(0, |number| number.trunc().clamp(0.0, most) as i64)
        };
        let minutes = field("reminderMinutes");
        Self {
            most_entries: within("maxEntries", MOST_ENTRIES),
            team_size: within("teamSize", LARGEST_TEAM).max(1),
            reminder: REMINDERS
                .into_iter()
                .find(|known| minutes == Some(*known as f64)),
        }
    }

    /// Why nobody signs up any more, once `count` did; `None` while it is open.
    pub fn why_closed(&self, event: &Model, count: u64) -> Option<String> {
        if is_over(event) {
            let why = "Les inscriptions sont fermées pour cet événement.";
            return Some(why.to_string());
        }
        let most = self.most_entries;
        let is_full = most > 0 && count >= most.unsigned_abs();
        is_full.then(|| format!("Cet événement est complet ({most} places)."))
    }
}

pub fn is_over(event: &Model) -> bool {
    matches!(
        event.status,
        EventStatus::Completed | EventStatus::Cancelled
    )
}
