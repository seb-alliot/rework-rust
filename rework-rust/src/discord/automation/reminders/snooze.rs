//! The buttons under a reminder, that put it off. They answer in private messages too.
use runique::prelude::Lang;

use super::tell;
use base_database::db::now;
use base_discord::requests::messages::components::{Button, Style};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_planning_reminders::snooze::{DELAYS, snooze};
use member_notifications::sending::DmButton;

/// The identifier of the reminder follows, then the minutes.
pub const PREFIX: &str = "rappel_snooze:";

const LABELS: [&str; 3] = [
    "x9_reminder_snooze_10m",
    "x9_reminder_snooze_1h",
    "x9_reminder_snooze_1d",
];

/// The name and the label of each button.
fn choices(reminder_id: &str, lang: Lang) -> impl Iterator<Item = (String, String)> {
    DELAYS.into_iter().zip(LABELS).map(move |(minutes, label)| {
        let name = format!("{PREFIX}{reminder_id}:{minutes}");
        (name, said(lang, label))
    })
}

/// Under a message of a channel.
pub fn buttons(reminder_id: &str, lang: Lang) -> Vec<Button> {
    choices(reminder_id, lang)
        .map(|(name, label)| Button::new(Style::Secondary, name, label))
        .collect()
}

/// Under a notification.
pub fn dm_buttons(reminder_id: &str, lang: Lang) -> Vec<DmButton> {
    choices(reminder_id, lang)
        .map(|(custom_id, label)| DmButton {
            custom_id,
            label,
            style: "SECONDARY",
        })
        .collect()
}

pub async fn put_off(call: &ComponentCall) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let named = call.custom_id.strip_prefix(PREFIX).unwrap_or_default();
    let (id, minutes) = named.split_once(':').unwrap_or((named, ""));
    let until = match minutes.parse() {
        Ok(minutes) => snooze(db, id, &call.user_id, minutes, now()).await?,
        Err(_) => None,
    };
    let told = match until {
        Some(until) => {
            let time = format!("<t:{}:R>", until.and_utc().timestamp());
            said_with(lang, "x9_reminder_snoozed", &[("time", &time)])
        }
        None => said(lang, "x9_reminder_snooze_unavailable"),
    };
    tell(call, told).await
}
