//! What the sections of the editor show around the fields of `EventSettings`.
use runique::prelude::*;

use super::answer::{Event, REMINDERS};
use guild_events::formulaires::EventSettings;
use pages_core::dashboard::shared::writing::translated_texts::{Texts, text, text_with};

const MINUTES_PER_HOUR: i64 = 60;

/// How a kind of event is called; one the page doesn't know is a custom event.
pub fn kind_label(kind: &str) -> String {
    text(match kind {
        "TOURNAMENT" => "ev_type_tournament",
        "QUIZ" => "ev_type_quiz",
        "CTF" => "ev_type_ctf",
        "ADVENT" => "ev_type_advent",
        "EGG_HUNT" => "ev_type_egg_hunt",
        _ => "ev_type_custom",
    })
}

/// The reminders of a custom event, as `(minutes, text)`.
pub fn reminders() -> Vec<(String, String)> {
    let none = ("0".to_string(), text("eve_reminder_none"));
    let others = REMINDERS.into_iter().map(|minutes| {
        let label = if minutes < MINUTES_PER_HOUR {
            text_with("eve_reminder_minutes", &[("count", &minutes.to_string())])
        } else {
            let hours = (minutes / MINUTES_PER_HOUR).to_string();
            text_with("eve_reminder_hours", &[("count", &hours)])
        };
        (minutes.to_string(), label)
    });
    std::iter::once(none).chain(others).collect()
}

/// An option of a `segmented`.
#[derive(Serialize)]
pub struct Pick {
    value: &'static str,
    label: String,
}

/// `components/events/tournament_settings.html`.
#[derive(Serialize)]
pub struct Tournament {
    is_live: bool,
    format: String,
    formats: Vec<Pick>,
    /// What each format means, by its value.
    format_hints: Texts,
    format_hint: String,
}

impl Tournament {
    pub fn of(form: &EventSettings, is_live: bool) -> Self {
        let format = form.format();
        let formats = [
            ("SINGLE", "tn_format_single", "tn_format_single_desc"),
            ("DOUBLE", "tn_format_double", "tn_format_double_desc"),
            ("GROUPS", "tn_format_groups", "tn_format_groups_desc"),
        ];
        Self {
            is_live,
            formats: formats
                .into_iter()
                .map(|(value, label, _)| Pick {
                    value,
                    label: text(label),
                })
                .collect(),
            format_hints: formats
                .into_iter()
                .map(|(value, _, hint)| (value, text(hint)))
                .collect(),
            format_hint: formats
                .into_iter()
                .find(|(value, ..)| *value == format)
                .map(|(.., hint)| text(hint))
                .unwrap_or_default(),
            format,
        }
    }
}

/// `components/events/launch.html`: where a quiz or a CTF is played, and what
/// starts it.
#[derive(Serialize)]
pub struct Launch {
    /// The picked trigger, empty for none.
    trigger: String,
    /// Shown while it has a trigger.
    status: String,
}

impl Launch {
    pub fn of(form: &EventSettings, event: &Event) -> Self {
        Self {
            trigger: form.trigger(),
            status: text(match event.trigger_status.as_deref() {
                Some("TRIGGERED") => "eve_trigger_triggered",
                Some("FAILED") => "eve_trigger_failed",
                _ => "eve_trigger_pending",
            }),
        }
    }
}

/// `components/events/seasonal_settings.html`.
#[derive(Serialize)]
pub struct Seasonal {
    is_hunt: bool,
    reward: String,
    rewards: Vec<Pick>,
    has_goal: bool,
}

impl Seasonal {
    pub fn of(form: &EventSettings, event: &Event) -> Self {
        Self {
            is_hunt: event.kind == "EGG_HUNT",
            reward: form.reward(),
            rewards: vec![
                Pick {
                    value: "COINS",
                    label: text("evs_reward_coins"),
                },
                Pick {
                    value: "XP",
                    label: text("evs_reward_xp"),
                },
            ],
            has_goal: form.has_goal(),
        }
    }
}
