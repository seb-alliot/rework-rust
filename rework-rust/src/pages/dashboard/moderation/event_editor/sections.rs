//! The sections of the editor, each as its component reads it.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::answer::{self, Event, MOST_ENTRIES, REMINDERS, flag, instant, number, string};
use crate::pages::dashboard::shared::translated_texts::{Texts, text, text_with};

const MINUTES_PER_HOUR: i64 = 60;
const BEST_OF: [i64; 4] = [1, 3, 5, 7];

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

/// An option of a `segmented` or of a select.
#[derive(Serialize)]
pub struct Pick {
    value: String,
    label: String,
    picked: bool,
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
    best_of: Vec<Pick>,
    /// The first one is "as the other matches".
    final_best_of: Vec<Pick>,
    set_detail: bool,
    third_place: bool,
    team_size: i64,
    group_count: i64,
    group_qualifiers: i64,
    max_entries: i64,
}

impl Tournament {
    pub fn of(config: &Value, is_live: bool) -> Self {
        let settings = &config["tournament"];
        let format = match string(settings, "format").as_str() {
            "DOUBLE" => "DOUBLE",
            "GROUPS" => "GROUPS",
            _ => "SINGLE",
        };
        let formats = [
            ("SINGLE", "tn_format_single", "tn_format_single_desc"),
            ("DOUBLE", "tn_format_double", "tn_format_double_desc"),
            ("GROUPS", "tn_format_groups", "tn_format_groups_desc"),
        ];
        let rounds = |picked: Option<i64>| {
            BEST_OF.into_iter().map(move |rounds| Pick {
                value: rounds.to_string(),
                label: format!("BO{rounds}"),
                picked: picked == Some(rounds),
            })
        };
        let final_best_of = number(settings, "finalBestOf");
        let same = Pick {
            value: String::new(),
            label: text("tn_same_best_of"),
            picked: final_best_of.is_none(),
        };
        Self {
            is_live,
            format: format.to_string(),
            formats: formats
                .into_iter()
                .map(|(value, label, _)| Pick {
                    value: value.to_string(),
                    label: text(label),
                    picked: value == format,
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
            best_of: rounds(Some(number(settings, "bestOf").unwrap_or(3))).collect(),
            final_best_of: std::iter::once(same).chain(rounds(final_best_of)).collect(),
            set_detail: flag(settings, "setDetail"),
            third_place: flag(settings, "thirdPlace"),
            team_size: number(settings, "teamSize").unwrap_or(1),
            group_count: number(settings, "groupCount").unwrap_or(2),
            group_qualifiers: number(settings, "groupQualifiers").unwrap_or(2),
            max_entries: number(settings, "maxEntries").unwrap_or(0),
        }
    }
}

/// `components/events/announcement.html`: where an event with registrations is
/// announced, when it happens and how one signs up.
#[derive(Serialize)]
pub struct Announcement {
    channel: String,
    form: String,
    trigger_type: String,
    /// Instants, empty without a date.
    starts_at: String,
    ends_at: String,
    location: String,
    /// What the form says of a tournament played in teams.
    is_tournament: bool,
    custom: Option<Custom>,
    creates_discord_event: bool,
    sends_embed: bool,
}

/// What only a custom event has.
#[derive(Serialize)]
struct Custom {
    max_entries: i64,
    most_entries: i64,
    reminders: Vec<Pick>,
}

impl Announcement {
    pub fn of(event: &Event, config: &Value) -> Self {
        let is_scheduled = event.trigger_type.as_deref() == Some("SCHEDULED");
        let reminder = number(config, "reminderMinutes").unwrap_or(0);
        let none = Pick {
            value: "0".to_string(),
            label: text("eve_reminder_none"),
            picked: reminder == 0,
        };
        let reminders = REMINDERS.into_iter().map(|minutes| Pick {
            value: minutes.to_string(),
            label: if minutes < MINUTES_PER_HOUR {
                text_with("eve_reminder_minutes", &[("count", &minutes.to_string())])
            } else {
                let hours = (minutes / MINUTES_PER_HOUR).to_string();
                text_with("eve_reminder_hours", &[("count", &hours)])
            },
            picked: minutes == reminder,
        });
        Self {
            channel: event.announcement_channel_id.clone().unwrap_or_default(),
            form: event.form_id.clone().unwrap_or_default(),
            trigger_type: event.trigger_type.clone().unwrap_or_default(),
            starts_at: instant(event.trigger_value.as_deref().filter(|_| is_scheduled)),
            ends_at: instant(config.get("endTime").and_then(Value::as_str)),
            location: string(config, "location"),
            is_tournament: event.kind == "TOURNAMENT",
            custom: (event.kind == "CUSTOM").then(|| Custom {
                max_entries: number(config, "maxEntries").unwrap_or(0),
                most_entries: MOST_ENTRIES,
                reminders: std::iter::once(none).chain(reminders).collect(),
            }),
            creates_discord_event: flag(config, "createDiscordEvent"),
            sends_embed: flag(config, "sendEmbed"),
        }
    }
}

/// `components/events/launch.html`: where a quiz or a CTF is played, and what
/// starts it.
#[derive(Serialize)]
pub struct Launch {
    channel: String,
    /// The picked trigger, empty for none.
    trigger: String,
    triggers: Vec<Pick>,
    /// The number of members that starts it, or the instant.
    member_count: String,
    starts_at: String,
    /// Shown while it has a trigger.
    status: String,
}

impl Launch {
    pub fn of(event: &Event) -> Self {
        let trigger = event.trigger_type.as_deref().unwrap_or_default();
        let value = event.trigger_value.as_deref();
        let triggers = [
            ("", "eve_trigger_manual"),
            ("MEMBER_COUNT", "eve_trigger_member_count"),
            ("SCHEDULED", "eve_trigger_scheduled"),
        ];
        Self {
            channel: event.channel_id.clone().unwrap_or_default(),
            trigger: trigger.to_string(),
            triggers: triggers
                .into_iter()
                .map(|(value, label)| Pick {
                    value: value.to_string(),
                    label: text(label),
                    picked: value == trigger,
                })
                .collect(),
            member_count: value
                .filter(|_| trigger == "MEMBER_COUNT")
                .unwrap_or_default()
                .to_string(),
            starts_at: instant(value.filter(|_| trigger == "SCHEDULED")),
            status: text(match event.trigger_status.as_deref() {
                Some("TRIGGERED") => "eve_trigger_triggered",
                Some("FAILED") => "eve_trigger_failed",
                _ => "eve_trigger_pending",
            }),
        }
    }
}

/// The two rewards of a seasonal event.
fn rewards(config: &Value) -> Vec<Pick> {
    let picked = if string(config, "rewardType") == "XP" {
        "XP"
    } else {
        "COINS"
    };
    [("COINS", "evs_reward_coins"), ("XP", "evs_reward_xp")]
        .into_iter()
        .map(|(value, label)| Pick {
            value: value.to_string(),
            label: text(label),
            picked: value == picked,
        })
        .collect()
}

/// A number of the settings as its field holds it, empty without one.
fn written(config: &Value, name: &str) -> String {
    number(config, name).map_or_else(String::new, |number| number.to_string())
}

fn picked(picks: &[Pick]) -> String {
    let picked = picks.iter().find(|pick| pick.picked);
    picked.map(|pick| pick.value.clone()).unwrap_or_default()
}

/// `components/events/seasonal_settings.html`, for an advent calendar.
#[derive(Serialize)]
pub struct Advent {
    start_date: String,
    days: String,
    rewards: Vec<Pick>,
    reward: String,
    daily_amount: String,
    final_amount: String,
    /// Identifiers, empty for none.
    pub completion_role: String,
    /// One line by box.
    messages: String,
}

impl Advent {
    pub fn of(config: &Value) -> Self {
        let messages = config.get("messages").and_then(Value::as_array);
        let lines = messages.into_iter().flatten().map(|line| line.as_str());
        let rewards = rewards(config);
        Self {
            start_date: string(config, "startDate"),
            days: written(config, "days"),
            reward: picked(&rewards),
            rewards,
            daily_amount: written(config, "dailyAmount"),
            final_amount: written(config, "finalAmount"),
            completion_role: string(config, "completionRoleId"),
            messages: lines
                .map(Option::unwrap_or_default)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}

/// The same component, for an egg hunt.
#[derive(Serialize)]
pub struct Hunt {
    /// Where the eggs are hidden.
    pub channels: Vec<String>,
    /// Instants.
    starts_at: String,
    ends_at: String,
    eggs_per_day: String,
    egg_lifetime: String,
    rewards: Vec<Pick>,
    reward: String,
    amount: String,
    golden_chance: String,
    golden_multiplier: String,
    goal_eggs: i64,
    pub goal_role: String,
}

impl Hunt {
    pub fn of(config: &Value) -> Self {
        let channels = config.get("channelIds").and_then(Value::as_array);
        let rewards = rewards(config);
        Self {
            channels: channels
                .into_iter()
                .flatten()
                .filter_map(|id| Some(id.as_str()?.to_string()))
                .collect(),
            starts_at: instant(config.get("startAt").and_then(Value::as_str)),
            ends_at: instant(config.get("endAt").and_then(Value::as_str)),
            eggs_per_day: written(config, "eggsPerDay"),
            egg_lifetime: written(config, "eggLifetimeMinutes"),
            reward: picked(&rewards),
            rewards,
            amount: written(config, "amount"),
            golden_chance: written(config, "goldenChance"),
            golden_multiplier: written(config, "goldenMultiplier"),
            goal_eggs: number(config, "goalEggs").unwrap_or(0),
            goal_role: string(config, "goalRoleId"),
        }
    }
}

/// A challenge of a CTF, in `components/events/ctf_challenges.html`.
#[derive(Serialize)]
pub struct Challenge {
    title: String,
    description: String,
    flag: String,
    points: i64,
    xp_reward: i64,
    role: String,
    image: String,
}

impl Challenge {
    pub fn of(challenge: &answer::Challenge) -> Self {
        Self {
            title: challenge.title.clone(),
            description: challenge.description.clone().unwrap_or_default(),
            flag: challenge.flag.clone(),
            points: challenge.points,
            xp_reward: challenge.xp_reward,
            role: challenge.role_id_reward.clone().unwrap_or_default(),
            image: challenge.image_url.clone().unwrap_or_default(),
        }
    }
}

/// A question of a quiz, in `components/events/quiz_questions.html`.
#[derive(Serialize)]
pub struct Question {
    text: String,
    image: String,
    options: Vec<Answered>,
}

/// An option of a question.
#[derive(Serialize)]
struct Answered {
    text: String,
    is_correct: bool,
}

impl Question {
    pub fn of(question: &answer::Question) -> Self {
        // A question always has a right answer: the first one for want of it.
        let correct = if question.correct_option_index < question.options.len() {
            question.correct_option_index
        } else {
            0
        };
        Self {
            text: question.text.clone(),
            image: question.image_url.clone().unwrap_or_default(),
            options: question
                .options
                .iter()
                .enumerate()
                .map(|(at, option)| Answered {
                    text: option.clone(),
                    is_correct: at == correct,
                })
                .collect(),
        }
    }
}
