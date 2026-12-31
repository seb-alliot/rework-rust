//! What the planning shows, whatever it comes from, and the layers it is in.
mod coverage;
mod layers;

use std::{borrow::Cow, collections::HashSet};

use runique::{
    chrono::{NaiveDate, TimeDelta},
    prelude::*,
};

use super::{
    answer::{
        Absence, Calendar, Call, Extra, Extras, Meeting, Person, Task, VoiceSession, name_of,
    },
    clock::Clock,
};
use coverage::coverage;
use tools::writing::translated_texts::text;

pub use coverage::coverage_threshold;
pub use layers::Layer;

/// How long an absence with no end is drawn.
const INDEFINITE: TimeDelta = TimeDelta::days(30);

/// An absence this long is shown as whole days.
const WHOLE_DAYS: TimeDelta = TimeDelta::hours(12);

pub enum Source<'a> {
    Meeting(&'a Meeting),
    Call(&'a Call),
    Absence(&'a Absence),
    Task(&'a Task),
    Voice(&'a VoiceSession),
    Extra(&'a Extra),
    /// The absents of a day with too many of them.
    Coverage(Vec<&'a str>),
}

pub struct Item<'a> {
    pub layer: Layer,
    pub id: Cow<'a, str>,
    pub title: Cow<'a, str>,
    /// Whose it is, for an absence or time spent talking.
    pub who: Option<Cow<'a, str>>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub is_whole_day: bool,
    /// The staff's records it is about.
    pub owners: Vec<&'a str>,
    pub source: Source<'a>,
}

impl<'a> Item<'a> {
    /// `meeting:id`, as `?open=` holds it.
    pub fn key(&self) -> String {
        format!("{}:{}", self.layer.about().key, self.id)
    }

    /// Whether it takes up a day or more: it is then drawn above the hours.
    pub fn is_long(&self) -> bool {
        self.is_whole_day || self.end - self.start >= TimeDelta::days(1)
    }

    pub fn covers(&self, day: &DayBounds) -> bool {
        day.hold(self.start, Some(self.end))
    }

    /// Whose color it takes when each person has theirs.
    pub fn owner(&self) -> Option<&'a str> {
        match &self.source {
            Source::Meeting(_) => None,
            _ => self.owners.first().copied(),
        }
    }

    pub fn of_meeting(meeting: &'a Meeting, staff: &[&'a Person]) -> Self {
        let start = meeting.scheduled_at;
        // It is the whole team's, but for those who said they won't come.
        let absent: HashSet<&str> = meeting
            .presences
            .iter()
            .filter(|presence| presence.status != "PRESENT")
            .map(|presence| presence.staff_user_id.as_str())
            .collect();
        Self {
            layer: Layer::Meeting,
            id: (&meeting.id).into(),
            title: (&meeting.title).into(),
            who: None,
            start,
            end: end_of(Layer::Meeting, start, meeting.ended_at),
            is_whole_day: false,
            owners: staff
                .iter()
                .map(|person| person.id.as_str())
                .filter(|id| !absent.contains(id))
                .collect(),
            source: Source::Meeting(meeting),
        }
    }

    pub fn of_call(call: &'a Call) -> Self {
        let start = call.scheduled_at;
        let guests = call
            .invitees
            .iter()
            .filter_map(|guest| guest.staff_member.as_ref())
            .map(|person| person.id.as_str())
            .filter(|id| *id != call.creator_id);
        Self {
            layer: Layer::Call,
            id: (&call.id).into(),
            title: (&call.title).into(),
            who: None,
            start,
            end: end_of(Layer::Call, start, call.ended_at),
            is_whole_day: false,
            owners: std::iter::once(call.creator_id.as_str())
                .chain(guests)
                .collect(),
            source: Source::Call(call),
        }
    }

    pub fn of_absence(absence: &'a Absence) -> Self {
        let start = absence.start_date;
        let end = absence.end_date.unwrap_or(if absence.is_indefinite {
            start + INDEFINITE
        } else {
            start
        });
        Self {
            layer: Layer::Absence,
            id: (&absence.id).into(),
            title: (&absence.reason).into(),
            who: Some(name_of(absence.staff_member.as_ref())),
            start,
            end,
            is_whole_day: absence.is_indefinite || end - start >= WHOLE_DAYS,
            owners: vec![&absence.staff_user_id],
            source: Source::Absence(absence),
        }
    }

    /// `at`: when it is due, or now for one that isn't.
    pub fn of_task(task: &'a Task, at: DateTime<Utc>) -> Self {
        Self {
            layer: Layer::Task,
            id: (&task.id).into(),
            title: (&task.title).into(),
            who: None,
            start: at,
            end: end_of(
                Layer::Task,
                at,
                task.duration_minutes
                    .map(|minutes| at + TimeDelta::minutes(minutes)),
            ),
            is_whole_day: false,
            owners: vec![&task.assignee_id],
            source: Source::Task(task),
        }
    }

    fn of_voice(session: &'a VoiceSession, now: DateTime<Utc>) -> Self {
        Self {
            layer: Layer::Voice,
            id: (&session.id).into(),
            title: session
                .channel_name
                .as_ref()
                .map_or_else(|| text("planning_type_voice"), |name| format!("#{name}"))
                .into(),
            who: Some(name_of(session.staff_member.as_ref())),
            start: session.joined_at,
            end: session.left_at.unwrap_or(now).max(session.joined_at),
            is_whole_day: false,
            owners: vec![&session.staff_user_id],
            source: Source::Voice(session),
        }
    }

    /// `None` for a kind added to the bot since.
    pub fn of_extra(extra: &'a Extra) -> Option<Self> {
        let layer = Layer::named(&extra.kind)?;
        Some(Self {
            layer,
            id: (&extra.id).into(),
            title: if layer == Layer::XpBoost && extra.title.is_empty() {
                extra.boost_title().into()
            } else {
                (&extra.title).into()
            },
            who: None,
            start: extra.start,
            end: end_of(layer, extra.start, extra.end),
            is_whole_day: false,
            owners: Vec::new(),
            source: Source::Extra(extra),
        })
    }
}

fn end_of(layer: Layer, start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> DateTime<Utc> {
    end.filter(|end| *end > start)
        .unwrap_or(start + layer.usual_length())
}

/// When a day starts, and when the next one does.
pub struct DayBounds {
    from: DateTime<Utc>,
    to: DateTime<Utc>,
}

impl DayBounds {
    pub fn of(day: NaiveDate, clock: &Clock) -> Self {
        Self {
            from: clock.midnight(day),
            to: clock.midnight(day + TimeDelta::days(1)),
        }
    }

    /// Whether what goes from `start` to `end`, or with no end, is on the day.
    fn hold(&self, start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> bool {
        start < self.to && end.is_none_or(|end| end > self.from || start >= self.from)
    }
}

/// All the layers over `days`, unsorted.
pub fn all_items<'a, 'b>(
    calendar: &'a Calendar,
    extras: &'a Extras,
    staff: &'a [&'a Person],
    days: &'a [NaiveDate],
    clock: &'b Clock,
) -> impl Iterator<Item = Item<'a>> + use<'a, 'b> {
    let meetings = calendar.meetings.iter();
    let tasks = calendar.tasks.iter();
    let sessions = calendar.voice_sessions.iter();
    let threshold = coverage_threshold(staff.len());
    meetings
        .map(|meeting| Item::of_meeting(meeting, staff))
        .chain(calendar.calls.iter().map(Item::of_call))
        .chain(calendar.absences.iter().map(Item::of_absence))
        .chain(tasks.filter_map(|task| Some(Item::of_task(task, task.due_date?))))
        .chain(sessions.map(|session| Item::of_voice(session, clock.now)))
        .chain(extras.items.iter().filter_map(Item::of_extra))
        .chain(
            days.iter()
                .filter_map(move |day| coverage(extras, *day, threshold, clock)),
        )
}
