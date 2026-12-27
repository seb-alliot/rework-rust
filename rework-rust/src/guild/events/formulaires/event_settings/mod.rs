//! `POST /dashboard/{guild_id}/events/edit/{event_id}`: the settings of an event,
//! of any kind. The page only draws those its kind has.
mod sent;
mod shown;

use form_shared::dashboard_text as text;
use runique::prelude::{serde_json::Value, *};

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

/// The places and the teams of a custom event: `customEvents/policy.ts` of the bot.
const CUSTOM: [Number; 2] = [("max_entries", "maxEntries", 0, Some(1000)), TEAM_SIZE];
/// Asked of a tournament and of a custom event alike.
const TEAM_SIZE: Number = ("team_size", "teamSize", 1, Some(10));
const TOURNAMENT: [Number; 4] = [
    ("group_count", "groupCount", 1, Some(16)),
    ("group_qualifiers", "groupQualifiers", 0, Some(8)),
    TEAM_SIZE,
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

impl EventSettings {
    pub const NAME: &'static str = "event";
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
