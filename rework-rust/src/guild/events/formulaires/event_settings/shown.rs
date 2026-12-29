//! An event written in its form.
use runique::chrono::SecondsFormat;
use runique::chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use super::{
    ADVENT, ANNOUNCED_IN, BEST_OF, CHANNEL, COMPLETION_ROLE, CUSTOM, DESCRIPTION, EMBED, END,
    Edited, EventSettings, FINAL_BEST_OF, FIRST_DAY, FORMAT, GOAL_ROLE, HIDDEN_IN, HUNT, MEMBERS,
    MESSAGES, Number, ON_DISCORD, PLACE, REMINDER, REWARD, SETS, SIGN_UP, START, THIRD, TITLE,
    TOURNAMENT, TRIGGER, ZONE,
};

fn whole_number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number as i64))
        .or_else(|| value.as_str()?.trim().parse().ok())
}

impl EventSettings {
    /// A field `datetime-local`.
    const WRITTEN: &'static str = "%Y-%m-%dT%H:%M";

    /// Shows `event`. Its dates are written on the clock of `zone`; the browser
    /// writes them again on its own.
    pub fn show(&mut self, event: &Edited, zone: &Tz) {
        let config = event.config;
        self.add_value(ZONE, zone.name());
        self.add_value(TITLE, event.title);
        self.add_value(DESCRIPTION, event.description);
        self.add_value(CHANNEL, event.channel_id);
        self.add_value(ANNOUNCED_IN, event.announcement_channel_id);
        self.add_value(SIGN_UP, event.form_id);
        let string = |name: &str| config[name].as_str().unwrap_or_default();
        match event.kind {
            "ADVENT" => {
                self.add_value(FIRST_DAY, string("startDate"));
                self.show_numbers(&ADVENT, config);
                self.show_reward(config);
                self.add_value(COMPLETION_ROLE, string("completionRoleId"));
                let messages = config["messages"].as_array().into_iter().flatten();
                let messages: Vec<&str> = messages
                    .map(|line| line.as_str().unwrap_or_default())
                    .collect();
                self.add_value(MESSAGES, &messages.join("\n"));
            }
            "EGG_HUNT" => {
                let channels = config["channelIds"].as_array().into_iter().flatten();
                let channels: Vec<&str> = channels.filter_map(Value::as_str).collect();
                self.add_value(HIDDEN_IN, &channels.join(","));
                self.show_date(START, config["startAt"].as_str(), zone);
                self.show_date(END, config["endAt"].as_str(), zone);
                self.show_numbers(&HUNT, config);
                self.show_reward(config);
                self.add_value(GOAL_ROLE, string("goalRoleId"));
            }
            "CUSTOM" | "TOURNAMENT" => {
                let is_scheduled = event.trigger_type == Some("SCHEDULED");
                self.show_date(START, event.trigger_value.filter(|_| is_scheduled), zone);
                self.show_date(END, config["endTime"].as_str(), zone);
                self.add_value(PLACE, string("location"));
                self.show_switch(ON_DISCORD, &config["createDiscordEvent"]);
                self.show_switch(EMBED, &config["sendEmbed"]);
                self.show_numbers(&CUSTOM, config);
                let reminder = whole_number(&config["reminderMinutes"]).unwrap_or(0);
                self.add_value(REMINDER, &reminder.to_string());
                if event.kind == "TOURNAMENT" {
                    self.show_tournament(&config["tournament"]);
                }
            }
            _ => {
                let trigger = event.trigger_type.unwrap_or_default();
                self.add_value(TRIGGER, trigger);
                let value = |wanted: &str| event.trigger_value.filter(|_| trigger == wanted);
                self.add_value(MEMBERS, value("MEMBER_COUNT").unwrap_or_default());
                self.show_date(START, value("SCHEDULED"), zone);
            }
        }
    }

    fn show_tournament(&mut self, settings: &Value) {
        let format = settings["format"].as_str();
        let format = format.filter(|format| matches!(*format, "DOUBLE" | "GROUPS"));
        self.add_value(FORMAT, format.unwrap_or("SINGLE"));
        let rounds = whole_number(&settings["bestOf"]).unwrap_or(3);
        self.add_value(BEST_OF, &rounds.to_string());
        let last = whole_number(&settings["finalBestOf"]);
        let last = last.map(|rounds| rounds.to_string());
        self.add_value(FINAL_BEST_OF, &last.unwrap_or_default());
        self.show_switch(SETS, &settings["setDetail"]);
        self.show_switch(THIRD, &settings["thirdPlace"]);
        self.show_numbers(&TOURNAMENT, settings);
    }

    fn show_reward(&mut self, config: &Value) {
        let is_xp = config["rewardType"] == "XP";
        self.add_value(REWARD, if is_xp { "XP" } else { "COINS" });
    }

    fn show_numbers(&mut self, numbers: &[Number], config: &Value) {
        for (field, name, ..) in numbers {
            let number = whole_number(&config[*name]).map(|number| number.to_string());
            self.add_value(field, &number.unwrap_or_default());
        }
    }

    fn show_switch(&mut self, name: &str, value: &Value) {
        self.add_value(name, &(*value == true).to_string());
    }

    /// `at`: an instant. The browser reads it in `data-instant`.
    fn show_date(&mut self, name: &str, at: Option<&str>, zone: &Tz) {
        let Some(at) = at.and_then(|at| at.parse::<DateTime<Utc>>().ok()) else {
            return;
        };
        let written = at.with_timezone(zone).format(Self::WRITTEN).to_string();
        self.add_value(name, &written);
        let instant = at.to_rfc3339_opts(SecondsFormat::Millis, true);
        self.forms_mut().field_attr(name, "data-instant", &instant);
    }
}
