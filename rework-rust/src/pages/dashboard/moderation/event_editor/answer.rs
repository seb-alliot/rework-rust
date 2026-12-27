//! What the bot answers about an event, and the settings it keeps in its
//! `config`, read as the Svelte dashboard completes them.
use runique::prelude::serde_json::{self, Value, json};
use runique::prelude::*;

use guild_events::formulaires::Edited;
use tools::forms::form_choices::Choice;

/// The most people a custom event takes, its largest teams, and the reminders it offers, in
/// minutes before it starts: `customEvents/policy.ts` of the bot.
pub const MOST_ENTRIES: i64 = 1000;
const LARGEST_TEAM: i64 = 10;
pub const REMINDERS: [i64; 5] = [15, 30, 60, 180, 1440];

/// `/events/{id}`.
#[derive(Deserialize)]
pub struct Answer {
    pub event: Option<Event>,
}

/// `/custom-forms`.
#[derive(Deserialize)]
pub struct Forms {
    #[serde(default)]
    pub forms: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub channel_id: Option<String>,
    pub announcement_channel_id: Option<String>,
    pub form_id: Option<String>,
    pub trigger_type: Option<String>,
    pub trigger_value: Option<String>,
    pub trigger_status: Option<String>,
    #[serde(default)]
    config: Value,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub ctf_challenges: Vec<Challenge>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    #[serde(default)]
    pub text: String,
    pub image_url: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub correct_option_index: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub flag: String,
    #[serde(default)]
    pub points: i32,
    #[serde(default)]
    pub xp_reward: i32,
    pub role_id_reward: Option<String>,
    pub image_url: Option<String>,
}

impl Event {
    /// As its form reads it, with its complete `config`.
    pub fn edited<'a>(&'a self, config: &'a Value) -> Edited<'a> {
        Edited {
            kind: &self.kind,
            title: &self.title,
            description: self.description.as_deref().unwrap_or_default(),
            channel_id: self.channel_id.as_deref().unwrap_or_default(),
            announcement_channel_id: self.announcement_channel_id.as_deref().unwrap_or_default(),
            form_id: self.form_id.as_deref().unwrap_or_default(),
            trigger_type: self.trigger_type.as_deref(),
            trigger_value: self.trigger_value.as_deref(),
            config,
        }
    }

    /// A button and a form to sign up, an announcement on Discord.
    pub fn has_registrations(&self) -> bool {
        matches!(self.kind.as_str(), "CUSTOM" | "TOURNAMENT")
    }

    /// The advent calendar and the egg hunt have settings of their own.
    pub fn is_seasonal(&self) -> bool {
        matches!(self.kind.as_str(), "ADVENT" | "EGG_HUNT")
    }

    /// Its settings with those it lacks: a seasonal one as the bot keeps it,
    /// another with its usual ones.
    pub fn config(&self) -> Value {
        let saved = self.config.as_object().cloned().unwrap_or_default();
        if self.is_seasonal() {
            return Value::Object(saved);
        }
        let mut config = json!({
            "createDiscordEvent": true,
            "sendEmbed": true,
            "location": "Discord",
            "endTime": "",
        });
        let tournament = saved.get("tournament").and_then(Value::as_object).cloned();
        let custom = custom_settings(&saved);
        if let Some(all) = config.as_object_mut() {
            all.extend(saved);
        }
        if self.kind == "TOURNAMENT" {
            let mut settings = json!({
                "format": "SINGLE",
                "bestOf": 3,
                "finalBestOf": null,
                "setDetail": false,
                "thirdPlace": false,
                "teamSize": 1,
                "groupCount": 2,
                "groupQualifiers": 2,
                "maxEntries": 0,
            });
            if let (Some(all), Some(saved)) = (settings.as_object_mut(), tournament) {
                all.extend(saved);
            }
            config["tournament"] = settings;
        }
        if self.kind == "CUSTOM" {
            config["maxEntries"] = custom.0.into();
            config["reminderMinutes"] = custom.1.into();
            config["teamSize"] = custom.2.into();
        }
        config
    }
}

/// The places, the reminder and the size of the teams of a custom event, within what the bot takes.
fn custom_settings(config: &serde_json::Map<String, Value>) -> (i64, i64, i64) {
    let number = |name: &str| {
        let value = config.get(name)?;
        value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok())
    };
    let entries = number("maxEntries").map_or(0, |entries| entries.trunc() as i64);
    let reminder = number("reminderMinutes")
        .map(|minutes| minutes as i64)
        .filter(|minutes| REMINDERS.contains(minutes))
        .unwrap_or(0);
    let team = number("teamSize").map_or(1, |size| size.trunc() as i64);
    (
        entries.clamp(0, MOST_ENTRIES),
        reminder,
        team.clamp(1, LARGEST_TEAM),
    )
}
