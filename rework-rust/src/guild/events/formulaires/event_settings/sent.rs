//! What the bot is sent once the form is filled.
use runique::{
    chrono::{NaiveDateTime, SecondsFormat},
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    ADVENT, ANNOUNCED_IN, BEST_OF, CHANNEL, COMPLETION_ROLE, CUSTOM, DESCRIPTION, EMBED, END,
    Edited, EventSettings, FINAL_BEST_OF, FIRST_DAY, FORMAT, GOAL_ROLE, HIDDEN_IN, HUNT, MEMBERS,
    Number, ON_DISCORD, PLACE, REMINDER, REWARD, SETS, SIGN_UP, START, THIRD, TITLE, TOURNAMENT,
    TRIGGER, ZONE,
};
use form_shared::{once_each, settings_parts::CheckedFields};

impl EventSettings {
    /// What the bot is sent to change `event`. `messages`: those of the calendar as
    /// they were sent, the field loses its first empty lines. `read`: the instant
    /// of a time written in the zone of that name.
    pub fn body(
        &self,
        event: &Edited,
        messages: &str,
        read: impl Fn(&str, NaiveDateTime) -> DateTime<Utc>,
    ) -> Value {
        let mut config = event.config.clone();
        let zone = self.value(ZONE);
        let date = |name: &str| {
            let written = self.cleaned::<NaiveDateTime>(name)?;
            let at = read(&zone, written);
            Some(at.to_rfc3339_opts(SecondsFormat::Millis, true))
        };
        let mut body = json!({
            "title": self.value(TITLE),
            "description": self.value(DESCRIPTION),
            "triggerType": event.trigger_type.filter(|kind| !kind.is_empty()),
            "triggerValue": event.trigger_value.filter(|value| !value.is_empty()),
        });
        match event.kind {
            "ADVENT" => {
                body["channelId"] = json!(self.picked(CHANNEL));
                config["startDate"] = self.value(FIRST_DAY).into();
                self.write_numbers(&ADVENT, &mut config);
                config["rewardType"] = self.value(REWARD).into();
                config["completionRoleId"] = json!(self.picked(COMPLETION_ROLE));
                // One line by box, the empty ones too: they keep the order.
                config["messages"] = messages.lines().map(str::to_string).collect();
            }
            "EGG_HUNT" => {
                body["channelId"] = json!(self.picked(CHANNEL));
                let channels = once_each(self.cleaned_enums::<String>(HIDDEN_IN));
                config["channelIds"] = json!(channels);
                config["startAt"] = date(START).unwrap_or_default().into();
                config["endAt"] = date(END).unwrap_or_default().into();
                self.write_numbers(&HUNT, &mut config);
                config["rewardType"] = self.value(REWARD).into();
                config["goalRoleId"] = json!(self.picked(GOAL_ROLE));
            }
            "CUSTOM" | "TOURNAMENT" => {
                body["announcementChannelId"] = json!(self.picked(ANNOUNCED_IN));
                body["formId"] = json!(self.picked(SIGN_UP));
                // With a date, the event starts by itself; without one, nothing
                // starts it.
                let start = date(START);
                body["triggerType"] = json!(start.as_ref().map(|_| "SCHEDULED"));
                body["triggerValue"] = json!(start);
                config["endTime"] = date(END).unwrap_or_default().into();
                config["location"] = self.value(PLACE).into();
                config["createDiscordEvent"] = self.is_on(ON_DISCORD).into();
                config["sendEmbed"] = self.is_on(EMBED).into();
                if event.kind == "CUSTOM" {
                    self.write_numbers(&CUSTOM, &mut config);
                    config["reminderMinutes"] = self.number(REMINDER).unwrap_or(0).into();
                } else {
                    self.write_tournament(&mut config["tournament"]);
                }
            }
            _ => {
                body["channelId"] = json!(self.picked(CHANNEL));
                let trigger = self.value(TRIGGER);
                let value = match trigger.as_str() {
                    "MEMBER_COUNT" => self.number(MEMBERS).map(|count| count.to_string()),
                    "SCHEDULED" => date(START),
                    _ => None,
                };
                body["triggerType"] = json!(Some(trigger).filter(|kind| !kind.is_empty()));
                body["triggerValue"] = json!(value);
            }
        }
        body["config"] = config;
        body
    }

    fn write_tournament(&self, settings: &mut Value) {
        settings["format"] = self.value(FORMAT).into();
        settings["bestOf"] = self.number(BEST_OF).unwrap_or(3).into();
        settings["finalBestOf"] = json!(self.number(FINAL_BEST_OF));
        settings["setDetail"] = self.is_on(SETS).into();
        settings["thirdPlace"] = self.is_on(THIRD).into();
        self.write_numbers(&TOURNAMENT, settings);
    }

    fn write_numbers(&self, numbers: &[Number], config: &mut Value) {
        for (field, name, ..) in numbers {
            config[*name] = self.number(field).unwrap_or(0).into();
        }
    }
}
