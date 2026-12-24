//! The quests in the list, and those ready to use.
use runique::prelude::*;

use super::bot_answers::{Answer, Quest};
use crate::objectives::{TEMPLATES, name_of};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

pub(super) const HOURS_PER_DAY: i64 = 24;

pub(super) const HOURS_PER_WEEK: i64 = 7 * HOURS_PER_DAY;

#[derive(Serialize)]
pub(super) struct List {
    configured: String,
    active: String,
    claimed: String,
    quests: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    description: String,
    is_on: bool,
    window: String,
    objective: String,
    /// The quest to finish before.
    locked_by: Option<String>,
    target: String,
    rewards: String,
    participants: String,
}

#[derive(Serialize)]
pub(super) struct Starter {
    href: String,
    icon: &'static str,
    pub(super) name: String,
    pub(super) description: String,
    details: String,
}

pub(super) fn starters(address: &str) -> Vec<Starter> {
    TEMPLATES
        .iter()
        .map(|start| Starter {
            href: format!("{address}?new={}", start.key),
            icon: start.icon,
            name: text(start.name),
            description: text(start.description),
            details: format!(
                "{} · {}",
                window_name(start.hours),
                name_of(start.objective)
            ),
        })
        .collect()
}

/// How often a quest starts over.
fn window_name(hours: i64) -> String {
    match hours {
        HOURS_PER_DAY => text("que_freq_daily"),
        HOURS_PER_WEEK => text("que_freq_weekly"),
        _ => format!("{hours} h"),
    }
}

impl Answer {
    pub(super) fn list(&self) -> List {
        let count = |count: usize| number(count as i64);
        List {
            configured: count(self.definitions.len()),
            active: count(
                self.definitions
                    .iter()
                    .filter(|quest| quest.enabled)
                    .count(),
            ),
            claimed: number(self.total_claimed),
            quests: self
                .definitions
                .iter()
                .map(|quest| self.row(quest))
                .collect(),
        }
    }

    fn row(&self, quest: &Quest) -> Row {
        let before = quest.prerequisite_quest_id.as_ref();
        let before =
            before.and_then(|before| self.definitions.iter().find(|quest| quest.id == *before));
        Row {
            id: quest.id.clone(),
            name: format!("{} {}", quest.emoji, quest.name).trim().to_string(),
            description: quest.description.clone(),
            is_on: quest.enabled,
            window: window_name(quest.window_hours),
            objective: name_of(&quest.objective),
            locked_by: before.map(|before| text_with("quz_locked_by", &[("name", &before.name)])),
            target: format!("{} {}", text("que_target_label"), number(quest.target)),
            rewards: quest.reward_summary(),
            participants: text_with(
                "que_participations",
                &[("count", &number(quest.participants))],
            ),
        }
    }
}
