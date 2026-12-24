//! The settings of the roles.
use runique::prelude::*;

use super::Known;
use pages_core::dashboard::shared::forms::form_choices::Choice;

/// The Discord roles of the staff and the channels of its announcements.
#[derive(Serialize)]
pub(super) struct Settings {
    pub(super) roles: Vec<Choice>,
    texts: Vec<Choice>,
    meetings: Vec<Choice>,
    voices: Vec<Choice>,
    base: String,
    test: String,
    former: String,
    announces: String,
    meeting_announces: String,
    meeting_voice: String,
}

impl Settings {
    pub(super) fn of(known: &Known) -> Self {
        let config = &known.staff.config;
        let server = known
            .staff_server
            .as_ref()
            .filter(|server| server.staff_guild_id.is_some());
        let staff_name = server
            .and_then(|server| {
                server
                    .staff_guild_name
                    .clone()
                    .or_else(|| server.staff_guild_id.clone())
            })
            .unwrap_or_default();
        let theirs = |channels: &[Choice], mark: &str| -> Vec<Choice> {
            channels
                .iter()
                .map(|channel| Choice {
                    id: channel.id.clone(),
                    name: format!("{mark}{} - Staff ({staff_name})", channel.name),
                })
                .collect()
        };
        let texts = known.texts.clone();
        let meetings = texts
            .iter()
            .cloned()
            .chain(server.map_or_else(Vec::new, |server| theirs(&server.channels, "#")))
            .collect();
        let voices = known
            .voices
            .iter()
            .map(|voice| Choice {
                id: voice.id.clone(),
                name: voice.name.trim_start_matches("🔊 ").to_string(),
            })
            .chain(server.map_or_else(Vec::new, |server| theirs(&server.voice_channels, "")))
            .collect();
        let kept = |value: &Option<String>| value.clone().unwrap_or_default();
        Self {
            roles: known.roles.clone(),
            texts,
            meetings,
            voices,
            base: kept(&config.base_staff_role_id),
            test: kept(&config.test_staff_role_id),
            former: kept(&config.former_staff_role_id),
            announces: kept(&config.staff_announcement_channel_id),
            meeting_announces: kept(&config.meeting_announcement_channel_id),
            meeting_voice: kept(&config.meeting_voice_channel_id),
        }
    }
}

/// A question, what it explains, and what goes with the answer.
pub(super) fn confirmation_text(question: &str, detail: &str, impacts: &[String]) -> String {
    let mut said = vec![question.to_string(), detail.to_string()];
    said.extend(impacts.iter().map(|impact| format!("• {impact}")));
    said.retain(|line| !line.is_empty());
    said.join("\n\n")
}
