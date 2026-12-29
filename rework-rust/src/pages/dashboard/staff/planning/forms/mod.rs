//! What is written over the planning: a new item of each kind, a meeting's
//! changes, the rights on calls.
mod calls;
mod times;

use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{
    Rights,
    address::{Address, Asked},
    answer::{Meeting, Named, Person, Superior},
    clock::{Clock, read_field},
    items::Layer,
};
use forms_planning::MOST_TIMES;
use times::Times;
use tools::{
    discord::emojis::Emojis,
    figures::measures::PageTab,
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::{text, text_with},
};

pub use calls::CallsForm;

/// A meeting's answer, a call's, an absence's, a task's, a server event's or a
/// reminder's: `kind` says which.
#[derive(Serialize)]
pub struct New<'a> {
    kind: &'static str,
    kinds: Vec<PageTab>,
    sends: String,
    start: String,
    end: String,
    times: Times,
    /// `Lun. 21 déc. · 18:00 – 19:00`, which the script keeps up to date.
    subtitle: String,
    zone: &'static str,
    zone_hint: String,
    most_repeats: u8,
    repeats: Vec<SelectOption>,
    reminder_repeats: Vec<SelectOption>,
    /// The kinds of absence and who may be told.
    reasons: Vec<SelectOption>,
    superiors: Vec<Named<'a>>,
    superior: &'a str,
    /// Said instead of the form.
    refusal: Option<String>,
    priorities: Vec<SelectOption>,
    staff: Vec<Named<'a>>,
    assignee: &'a str,
    /// Someone else it is added for: the first guest of a call.
    guest: &'a str,
    channels: &'a [Choice],
    /// The whole form, from the few fields of the bubble.
    whole: String,
    after: String,
}

#[derive(Serialize)]
pub struct Edited<'a> {
    sends: String,
    title: &'a str,
    description: &'a str,
    times: Times,
    timezone: &'a str,
    zone: &'static str,
    emojis: Emojis,
    after: String,
}

/// What the form of a new item picks from.
pub struct Choices<'a> {
    pub staff: &'a [&'a Person],
    pub me: Option<&'a Person>,
    pub superiors: &'a [Superior],
    pub channels: &'a [Choice],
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

/// `None`, then the repeats of `names`, each with its value.
fn repeats(names: &[(&str, &str)]) -> Vec<SelectOption> {
    let never = SelectOption::of("", "planning_repeat_none", true);
    let others = names
        .iter()
        .map(|(value, name)| SelectOption::of(value, name, false));
    std::iter::once(never).chain(others).collect()
}

fn reasons() -> Vec<SelectOption> {
    vec![
        SelectOption::of("Vacances", "planning_absence_type_holidays", false),
        SelectOption::of("Maladie", "planning_absence_type_sick", false),
        SelectOption::of("Examens", "planning_absence_type_exams", false),
        SelectOption::of("Autre", "planning_absence_type_other", true),
    ]
}

/// The tab of each kind, which keeps what is filled already.
fn tabs(kinds: &[Layer], active: Layer, opening: &impl Fn(&str) -> String) -> Vec<PageTab> {
    let tab = |kind: &Layer| {
        let about = kind.about();
        PageTab {
            label: text(match kind {
                Layer::ServerEvent => "planning_tab_short_event",
                Layer::Reminder => "planning_tab_short_reminder",
                _ => about.label,
            }),
            icon: about.icon,
            href: opening(about.key),
            active: *kind == active,
        }
    };
    kinds.iter().map(tab).collect()
}

/// When a new item starts and ends, as asked or in the next hour.
fn hours(asked: &Asked, clock: &Clock) -> (DateTime<Utc>, DateTime<Utc>) {
    let read = |written: &Option<String>| {
        let written = read_field(written.as_deref()?)?;
        Some(clock.instant(written))
    };
    let start = read(&asked.at).unwrap_or_else(|| next_half_hour(clock));
    let end = read(&asked.until)
        .filter(|end| *end > start)
        .unwrap_or(start + TimeDelta::hours(1));
    (start, end)
}

impl<'a> New<'a> {
    /// `None` when nothing is being added.
    pub fn asked(
        asked: &'a Asked,
        address: &Address,
        clock: &Clock,
        rights: &Rights,
        choices: Choices<'a>,
    ) -> Option<Self> {
        let wanted = asked.new.as_deref()?;
        let kinds = kinds(rights);
        let layer = Layer::named(wanted)
            .filter(|layer| kinds.contains(layer))
            .unwrap_or(Layer::Meeting);
        let kind = layer.about().key;
        let (start, end) = hours(asked, clock);
        let (at, until) = (clock.field(&start), clock.field(&end));
        let person = asked.person.as_deref().unwrap_or_default();
        let opening = |kind: &str| {
            address.with(&[
                ("new", kind),
                ("at", &at),
                ("until", &until),
                ("person", person),
            ])
        };
        let Choices { me, superiors, .. } = choices;
        let my_id = me.map(|me| me.id.as_str());
        let zone = clock.zone.name();
        // The tutor first: they follow the member day to day.
        let tutor = superiors.iter().find(|superior| superior.reason == "tutor");
        Some(Self {
            kind,
            kinds: tabs(&kinds, layer, &opening),
            sends: address.to(&format!("/new/{kind}")),
            whole: opening(kind),
            subtitle: times::subtitle(clock, &start, has_end(layer).then_some(&end)),
            times: Times::of(clock, &start, &end),
            zone_hint: text_with(
                "planning_datetime_hint_diff_short",
                &[("server", &zone.replace('_', " "))],
            ),
            zone,
            most_repeats: MOST_TIMES,
            repeats: repeats(&[
                ("weekly", "planning_repeat_weekly"),
                ("biweekly", "planning_repeat_biweekly"),
                ("monthly", "planning_repeat_monthly"),
            ]),
            reminder_repeats: repeats(&[
                ("daily", "planning_repeat_daily"),
                ("weekly", "planning_repeat_weekly"),
                ("monthly", "planning_repeat_monthly"),
            ]),
            reasons: reasons(),
            superior: tutor.map_or("", |tutor| &tutor.user_id),
            superiors: superiors.iter().map(told).collect(),
            refusal: match layer {
                Layer::Absence if me.is_none() => Some(text("planning_err_not_staff")),
                Layer::Absence if superiors.is_empty() => Some(text("planning_superior_none")),
                _ => None,
            },
            priorities: vec![
                SelectOption::of("LOW", "planning_priority_low", false),
                SelectOption::of("MEDIUM", "planning_priority_medium", true),
                SelectOption::of("HIGH", "planning_priority_high", false),
            ],
            assignee: if person.is_empty() {
                my_id.unwrap_or_default()
            } else {
                person
            },
            guest: if my_id == Some(person) { "" } else { person },
            // One doesn't invite oneself.
            staff: choices
                .staff
                .iter()
                .filter(|person| layer != Layer::Call || my_id != Some(&person.id))
                .map(|person| person.named())
                .collect(),
            channels: choices.channels,
            after: address.here(),
            start: at,
            end: until,
        })
    }
}

/// The others are at a time, for as long as it takes.
fn has_end(layer: Layer) -> bool {
    matches!(layer, Layer::Meeting | Layer::Absence | Layer::ServerEvent)
}

/// An hour from now, on the next half hour.
fn next_half_hour(clock: &Clock) -> DateTime<Utc> {
    let later = clock.now + TimeDelta::hours(1);
    let past = clock.minutes(&later) % 30;
    let seconds = later.timestamp().rem_euclid(60);
    later + TimeDelta::minutes(30 - past) - TimeDelta::seconds(seconds)
}

fn told(superior: &Superior) -> Named<'_> {
    let why = match superior.reason.as_str() {
        "tutor" => text("planning_superior_tutor"),
        "owner" => text("planning_superior_owner"),
        _ => superior.grade.clone().unwrap_or_default(),
    };
    Named {
        id: &superior.user_id,
        name: format!("{} · {why}", superior.display_name).into(),
    }
}

impl<'a> Edited<'a> {
    pub fn of(meeting: &'a Meeting, address: &Address, guild_id: &str, clock: &Clock) -> Self {
        // Read again where it was written.
        let there = clock.elsewhere(meeting.timezone.as_deref());
        let end = meeting
            .ended_at
            .unwrap_or(meeting.scheduled_at + TimeDelta::hours(1));
        Self {
            sends: address.to(&format!("/meetings/{}", meeting.id)),
            title: &meeting.title,
            description: meeting.description.as_deref().unwrap_or_default(),
            times: Times::of(&there, &meeting.scheduled_at, &end),
            timezone: meeting.timezone.as_deref().unwrap_or_default(),
            zone: clock.zone.name(),
            emojis: Emojis::of(guild_id),
            after: address.here(),
        }
    }
}
