//! `POST /dashboard/{guild_id}/events/edit/{event_id}`: the settings of an event,
//! of any kind. The page only draws those its kind has.
use chrono::{NaiveDateTime, SecondsFormat};
use chrono_tz::Tz;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use form_shared::once_each;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct EventSettings {
    pub form: Forms,
}

const LONGEST_TITLE: u32 = 100;

const TITLE: &str = "title";
const DESCRIPTION: &str = "description";
/// The zone the dates are written in: that of the browser, once its script said so.
const ZONE: &str = "timezone";
const CHANNEL: &str = "channel_id";
const ANNOUNCED_IN: &str = "announcement_channel_id";
const SIGN_UP: &str = "form_id";
const START: &str = "starts_at";
const END: &str = "ends_at";
const PLACE: &str = "location";
const REMINDER: &str = "reminder_minutes";
const ON_DISCORD: &str = "creates_discord_event";
const EMBED: &str = "sends_embed";
const TRIGGER: &str = "trigger";
const MEMBERS: &str = "member_count";
const FORMAT: &str = "format";
const BEST_OF: &str = "best_of";
const FINAL_BEST_OF: &str = "final_best_of";
const SETS: &str = "set_detail";
const THIRD: &str = "third_place";
const FIRST_DAY: &str = "start_date";
const REWARD: &str = "reward_type";
const COMPLETION_ROLE: &str = "completion_role_id";
/// The surprises of an advent calendar.
pub const MESSAGES: &str = "messages";
const HIDDEN_IN: &str = "egg_channels";
const GOAL_ROLE: &str = "goal_role_id";

/// A number of the settings: its field, its name in `config`, its bounds.
type Number = (&'static str, &'static str, i64, Option<i64>);

/// The places of a custom event: `customEvents/policy.ts` of the bot.
const CUSTOM: [Number; 1] = [("max_entries", "maxEntries", 0, Some(1000))];
const TOURNAMENT: [Number; 4] = [
    ("group_count", "groupCount", 1, Some(16)),
    ("group_qualifiers", "groupQualifiers", 0, Some(8)),
    ("team_size", "teamSize", 1, Some(10)),
    ("most_teams", "maxEntries", 0, Some(256)),
];
const ADVENT: [Number; 3] = [
    ("days", "days", 1, Some(31)),
    ("daily_amount", "dailyAmount", 0, Some(100_000)),
    ("final_amount", "finalAmount", 0, Some(100_000)),
];
const HUNT: [Number; 6] = [
    ("eggs_per_day", "eggsPerDay", 1, Some(96)),
    ("egg_lifetime", "eggLifetimeMinutes", 5, Some(1440)),
    ("egg_amount", "amount", 0, Some(100_000)),
    ("golden_chance", "goldenChance", 0, Some(50)),
    ("golden_multiplier", "goldenMultiplier", 2, Some(20)),
    ("goal_eggs", "goalEggs", 0, None),
];

/// What the event is, from which its settings are read.
pub struct Edited<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub channel_id: &'a str,
    pub announcement_channel_id: &'a str,
    pub form_id: &'a str,
    pub trigger_type: Option<&'a str>,
    pub trigger_value: Option<&'a str>,
    /// Complete: with what the bot takes for what was never saved.
    pub config: &'a Value,
}

/// The choices of the lists, as `(value, text)`.
pub struct Offered {
    pub channels: Vec<(String, String)>,
    pub roles: Vec<(String, String)>,
    pub forms: Vec<(String, String)>,
    pub reminders: Vec<(String, String)>,
}

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

fn whole_number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number as i64))
        .or_else(|| value.as_str()?.trim().parse().ok())
}

impl EventSettings {
    pub const NAME: &'static str = "event";
    /// A field `datetime-local`.
    const WRITTEN: &'static str = "%Y-%m-%dT%H:%M";

    /// Gives the lists their choices: before `try_form`.
    pub fn offer(&mut self, offered: Offered) {
        let form = self.forms_mut();
        for name in [CHANNEL, ANNOUNCED_IN, HIDDEN_IN] {
            form.field_choices(name, "", offered.channels.clone());
        }
        for name in [COMPLETION_ROLE, GOAL_ROLE] {
            form.field_choices(name, "", offered.roles.clone());
        }
        form.field_choices(SIGN_UP, "", offered.forms);
        form.field_choices(REMINDER, "", offered.reminders);
    }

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

    /// What the page shows around the fields.
    pub fn format(&self) -> String {
        self.value(FORMAT)
    }

    pub fn reward(&self) -> String {
        self.value(REWARD)
    }

    pub fn trigger(&self) -> String {
        self.value(TRIGGER)
    }

    pub fn has_goal(&self) -> bool {
        self.number("goal_eggs").is_some_and(|eggs| eggs > 0)
    }

    pub fn is_for_teams(&self) -> bool {
        self.number("team_size").is_some_and(|size| size > 1)
    }

    fn value(&self, name: &str) -> String {
        let field = self.form.fields().get(name);
        field
            .map(|field| field.value().to_string())
            .unwrap_or_default()
    }

    fn number(&self, name: &str) -> Option<i64> {
        self.value(name).trim().parse().ok()
    }

    fn picked(&self, name: &str) -> Option<String> {
        Some(self.value(name)).filter(|id| !id.is_empty())
    }

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    fn register_list(form: &mut Forms, name: &str, none: &str) {
        form.field(&ChoiceField::new(name));
        form.field_attr(name, "class", "event-editor__wide");
        if !none.is_empty() {
            form.field_placeholder(name, &text(none));
        }
    }
}

impl FormAccess for EventSettings {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text(TITLE).max_length(LONGEST_TITLE, ""));
        form.field_required(TITLE, true)
            .field_label(TITLE, &text("eve_field_title"));
        form.field(&TextField::plaintext(DESCRIPTION).rows(4));
        form.field_label(DESCRIPTION, &text("eve_field_description"))
            .field_placeholder(DESCRIPTION, &text("eve_desc_placeholder"))
            .field_attr(DESCRIPTION, "aria-describedby", "event-description-hint");
        form.field(&HiddenField::new(ZONE));

        for (name, none) in [
            // What none means depends on the kind: `name_no_channel`.
            (CHANNEL, "eve_channel_pick"),
            (ANNOUNCED_IN, "eve_channel_none"),
            (SIGN_UP, "eve_form_none"),
            (COMPLETION_ROLE, "eve_role_none"),
            (GOAL_ROLE, "eve_role_none"),
            (REMINDER, ""),
        ] {
            Self::register_list(form, name, none);
        }
        for name in [CHANNEL, ANNOUNCED_IN] {
            form.field_attr(name, "data-channel-list", "");
        }
        for name in [START, END] {
            form.field(&DateTimeField::new(name));
            form.field_attr(name, "class", "event-editor__wide");
        }
        form.field(&TextField::text(PLACE));
        form.field_placeholder(PLACE, &text("eve_location_ph"))
            .field_attr(PLACE, "class", "event-editor__wide");
        for (name, label) in [
            (ON_DISCORD, "eve_create_discord_event"),
            (EMBED, "eve_send_announcement_embed"),
            (SETS, "tn_field_set_detail"),
            (THIRD, "tn_field_third_place"),
        ] {
            form.field(&BooleanField::new(name));
            form.field_attr(name, "aria-label", &text(label));
        }

        Self::register_list(form, TRIGGER, "eve_trigger_manual");
        form.field_choices(
            TRIGGER,
            "",
            vec![
                ("MEMBER_COUNT".into(), text("eve_trigger_member_count")),
                ("SCHEDULED".into(), text("eve_trigger_scheduled")),
            ],
        );
        form.field(&NumericField::integer(MEMBERS).min_i64(1, ""));
        form.field_placeholder(MEMBERS, "1000")
            .field_attr(MEMBERS, "class", "event-editor__count");

        // Drawn by the page, as buttons side by side.
        for (name, choices) in [
            (FORMAT, vec!["SINGLE", "DOUBLE", "GROUPS"]),
            (REWARD, vec!["COINS", "XP"]),
        ] {
            let mut field = ChoiceField::new(name);
            for choice in choices {
                field = field.add_choice(choice, choice);
            }
            form.field(&field);
        }
        for name in [BEST_OF, FINAL_BEST_OF] {
            let mut field = ChoiceField::new(name);
            for rounds in [1, 3, 5, 7] {
                field = field.add_choice(&rounds.to_string(), &format!("BO{rounds}"));
            }
            form.field(&field);
        }
        form.field_placeholder(FINAL_BEST_OF, &text("tn_same_best_of"));

        for numbers in [&CUSTOM[..], &TOURNAMENT, &ADVENT, &HUNT] {
            for (name, _, least, most) in numbers {
                let mut field = NumericField::integer(name).min_i64(*least, "");
                if let Some(most) = most {
                    field = field.max_i64(*most, "");
                }
                form.field(&field);
                form.field_attr(name, "class", "event-editor__number");
            }
        }

        form.field(&DateField::new(FIRST_DAY));
        form.field(&TextField::plaintext(MESSAGES).rows(8));
        form.field_attr(MESSAGES, "class", "event-editor__messages");
        form.field(&ChoiceField::new(HIDDEN_IN).multiple());
        form.field_placeholder(HIDDEN_IN, &text("evs_egg_channels_ph"));
    }
}

impl EventSettings {
    /// An egg hunt may be announced nowhere, where the others are played in a
    /// channel.
    pub fn name_no_channel(&mut self) {
        self.forms_mut()
            .field_placeholder(CHANNEL, &text("eve_channel_none"));
    }
}

impl RuniqueForm for EventSettings {}
