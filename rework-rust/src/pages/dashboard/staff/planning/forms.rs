//! What is written over the planning: a new item of each kind, a meeting's
//! changes, the rights on calls.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Rights,
    address::{Address, Asked},
    answer::{CallRights, Meeting, Person, Superior, Superiors},
    clock::{Clock, read_field},
    items::Layer,
};
use crate::pages::dashboard::shared::{
    emojis::Emojis,
    form_choices::{Choice, SelectOption},
    measures::PageTab,
    translated_texts::{text, text_with},
};

/// The most a meeting repeats: each one makes its event on Discord.
const MOST_REPEATS: u8 = 12;

/// A meeting's answer, a call's, an absence's, a task's, a server event's or a
/// reminder's: `kind` says which.
#[derive(Serialize)]
pub struct New {
    kind: &'static str,
    kinds: Vec<PageTab>,
    writes: String,
    /// What the fields are added to, in JSON.
    body: String,
    start: String,
    end: String,
    zone: String,
    zone_hint: String,
    most_repeats: u8,
    repeats: Vec<SelectOption>,
    /// The kinds of absence and who may be told.
    reasons: Vec<SelectOption>,
    superiors: Vec<Choice>,
    superior: String,
    /// Said instead of the form.
    refusal: Option<String>,
    priorities: Vec<SelectOption>,
    staff: Vec<Choice>,
    assignee: String,
    /// Someone else it is added for: the first guest of a call.
    guest: String,
    channels: Vec<Choice>,
    /// The whole form, from the few fields of the bubble.
    whole: String,
    after: String,
}

#[derive(Serialize)]
pub struct Edited {
    writes: String,
    title: String,
    description: String,
    start: String,
    end: String,
    timezone: String,
    zone: String,
    emojis: Emojis,
    after: String,
}

#[derive(Serialize)]
pub struct CallsForm {
    writes: String,
    is_restricted: bool,
    roles: Vec<Pick>,
    members: Vec<Pick>,
}

#[derive(Serialize)]
struct Pick {
    id: String,
    name: String,
    picked: bool,
}

/// What the form of a new item picks from.
pub struct Choices<'a> {
    pub staff: &'a [&'a Person],
    pub me: Option<&'a Person>,
    pub superiors: Superiors,
    pub channels: Vec<Choice>,
}

/// The kinds the member may add.
pub fn kinds(rights: &Rights) -> Vec<Layer> {
    [
        (Layer::Meeting, true),
        (Layer::Call, rights.creates_calls),
        (Layer::Absence, true),
        (Layer::Task, true),
        (Layer::ServerEvent, rights.creates_events),
        (Layer::Reminder, true),
    ]
    .into_iter()
    .filter_map(|(layer, may)| may.then_some(layer))
    .collect()
}

impl New {
    /// `None` when nothing is being added.
    pub fn asked(
        asked: &Asked,
        address: &Address,
        api: &str,
        clock: &Clock,
        rights: &Rights,
        choices: Choices,
    ) -> Option<Self> {
        let wanted = asked.new.as_deref()?;
        let kinds = kinds(rights);
        let layer = Layer::named(wanted)
            .filter(|layer| kinds.contains(layer))
            .unwrap_or(Layer::Meeting);
        let kind = layer.about().key;
        let start = asked
            .at
            .as_deref()
            .and_then(read_field)
            .map_or_else(|| next_half_hour(clock), |at| clock.instant(at));
        let at = clock.field(&start);
        let end = asked
            .until
            .as_deref()
            .and_then(read_field)
            .map(|until| clock.instant(until))
            .filter(|until| *until > start)
            .unwrap_or(start + TimeDelta::hours(1));
        let until = clock.field(&end);
        let person = asked.person.as_deref().unwrap_or_default();
        let me = choices.me;
        let (path, body) = match layer {
            Layer::Call => ("calls", json!({ "isTempChannel": true })),
            Layer::Absence => (
                "absences",
                json!({
                    "staffUserId": me.map(|me| &me.user_id),
                    "confirmIndefinite": false,
                }),
            ),
            Layer::Task => ("tasks", json!({})),
            Layer::ServerEvent => (
                "events",
                json!({ "type": "CUSTOM", "createDiscordEvent": true }),
            ),
            Layer::Reminder => ("reminders", json!({})),
            _ => ("meetings", json!({})),
        };
        let refusal = match layer {
            Layer::Absence if me.is_none() => Some(text("planning_err_not_staff")),
            Layer::Absence if choices.superiors.superiors.is_empty() => {
                Some(text("planning_superior_none"))
            }
            _ => None,
        };
        let zone = clock.zone.name().to_owned();
        Some(Self {
            kind,
            kinds: kinds
                .into_iter()
                .map(|other| {
                    let about = other.about();
                    PageTab {
                        label: text(match other {
                            Layer::ServerEvent => "planning_tab_short_event",
                            Layer::Reminder => "planning_tab_short_reminder",
                            _ => about.label,
                        }),
                        icon: about.icon,
                        href: address.with(&[
                            ("new", about.key),
                            ("at", &at),
                            ("until", &until),
                            ("person", person),
                        ]),
                        active: other == layer,
                    }
                })
                .collect(),
            writes: format!("POST {api}/{path}"),
            body: body.to_string(),
            whole: address.with(&[
                ("new", kind),
                ("at", &at),
                ("until", &until),
                ("person", person),
            ]),
            end: until,
            start: at,
            zone_hint: text_with(
                "planning_datetime_hint_diff_short",
                &[("server", &zone.replace('_', " "))],
            ),
            zone,
            most_repeats: MOST_REPEATS,
            repeats: vec![
                SelectOption::of("", "planning_repeat_none", true),
                SelectOption::of("weekly", "planning_repeat_weekly", false),
                SelectOption::of("biweekly", "planning_repeat_biweekly", false),
                SelectOption::of("monthly", "planning_repeat_monthly", false),
            ],
            reasons: vec![
                SelectOption::of("Vacances", "planning_absence_type_holidays", false),
                SelectOption::of("Maladie", "planning_absence_type_sick", false),
                SelectOption::of("Examens", "planning_absence_type_exams", false),
                SelectOption::of("Autre", "planning_absence_type_other", true),
            ],
            // The tutor first: they follow the member day to day.
            superior: choices
                .superiors
                .superiors
                .iter()
                .find(|superior| superior.reason == "tutor")
                .map(|superior| superior.user_id.clone())
                .unwrap_or_default(),
            superiors: choices
                .superiors
                .superiors
                .iter()
                .map(superior_choice)
                .collect(),
            refusal,
            priorities: vec![
                SelectOption::of("LOW", "planning_priority_low", false),
                SelectOption::of("MEDIUM", "planning_priority_medium", true),
                SelectOption::of("HIGH", "planning_priority_high", false),
            ],
            assignee: if person.is_empty() {
                me.map(|me| me.id.clone()).unwrap_or_default()
            } else {
                person.to_owned()
            },
            guest: if me.is_some_and(|me| me.id == person) {
                String::new()
            } else {
                person.to_owned()
            },
            // One doesn't invite oneself.
            staff: choices
                .staff
                .iter()
                .filter(|person| layer != Layer::Call || me.is_none_or(|me| me.id != person.id))
                .map(|person| Choice {
                    id: person.id.clone(),
                    name: person.name(),
                })
                .collect(),
            channels: choices.channels,
            after: address.here(),
        })
    }
}

/// An hour from now, on the next half hour.
fn next_half_hour(clock: &Clock) -> DateTime<Utc> {
    let later = clock.now + TimeDelta::hours(1);
    let past = clock.minutes(&later) % 30;
    let seconds = later.timestamp().rem_euclid(60);
    later + TimeDelta::minutes(30 - past) - TimeDelta::seconds(seconds)
}

fn superior_choice(superior: &Superior) -> Choice {
    let why = match superior.reason.as_str() {
        "tutor" => text("planning_superior_tutor"),
        "owner" => text("planning_superior_owner"),
        _ => superior.grade.clone().unwrap_or_default(),
    };
    Choice {
        id: superior.user_id.clone(),
        name: format!("{} · {why}", superior.display_name),
    }
}

impl Edited {
    pub fn of(
        meeting: &Meeting,
        address: &Address,
        guild_id: &str,
        api: &str,
        clock: &Clock,
    ) -> Self {
        // Read again where it was written.
        let there = clock.elsewhere(meeting.timezone.as_deref());
        let end = meeting
            .ended_at
            .unwrap_or(meeting.scheduled_at + TimeDelta::hours(1));
        Self {
            writes: format!("PATCH {api}/meetings/{}", meeting.id),
            title: meeting.title.clone(),
            description: meeting.description.clone().unwrap_or_default(),
            start: there.field(&meeting.scheduled_at),
            end: there.field(&end),
            timezone: meeting.timezone.clone().unwrap_or_default(),
            zone: clock.zone.name().to_owned(),
            emojis: Emojis::of(guild_id),
            after: address.here(),
        }
    }
}

impl CallsForm {
    /// `names`: those of the members who already have the right.
    pub fn of(
        rights: &CallRights,
        roles: Vec<Choice>,
        names: &HashMap<String, String>,
        api: &str,
    ) -> Self {
        Self {
            writes: format!("POST {api}/calls/config"),
            is_restricted: rights.mode == "RESTRICTED",
            roles: roles
                .into_iter()
                .map(|role| Pick {
                    picked: rights.allowed_role_ids.contains(&role.id),
                    id: role.id,
                    name: role.name,
                })
                .collect(),
            members: rights
                .allowed_user_ids
                .iter()
                .map(|id| Pick {
                    id: id.clone(),
                    name: names.get(id).unwrap_or(id).clone(),
                    picked: true,
                })
                .collect(),
        }
    }
}
