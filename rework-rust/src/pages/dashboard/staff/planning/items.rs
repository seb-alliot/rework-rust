//! What the planning shows, whatever it comes from, and the layers it is in.
use std::collections::HashSet;

use chrono::{NaiveDate, TimeDelta};
use runique::prelude::*;

use super::{
    answer::{
        Absence, Calendar, Call, Extra, Extras, Meeting, Person, Task, VoiceSession, name_of,
    },
    clock::{Clock, MINUTES_PER_DAY},
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// How long an absence with no end is drawn.
const INDEFINITE: TimeDelta = TimeDelta::days(30);
/// An absence this long is shown as whole days.
const WHOLE_DAYS: TimeDelta = TimeDelta::hours(12);
/// The absents worth a warning: this share of the staff, and this many at least.
const FEWEST_ABSENTS: usize = 2;
const STAFF_BY_WARNING: usize = 4;

/// What can be shown or hidden as a whole.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Layer {
    Meeting,
    Call,
    Absence,
    Task,
    Coverage,
    Voice,
    Reminder,
    ServerEvent,
    Giveaway,
    Tournament,
    Lottery,
    Schedule,
    TestingEnd,
    SanctionEnd,
}

pub struct About {
    /// Its name in the address and in the bot's answers.
    pub key: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    /// Its name in the list of layers.
    pub plural: &'static str,
}

impl Layer {
    pub const STAFF: [Self; 6] = [
        Self::Meeting,
        Self::Call,
        Self::Absence,
        Self::Task,
        Self::Coverage,
        Self::Voice,
    ];
    /// Those of the rest of the server, only read here.
    pub const SERVER: [Self; 8] = [
        Self::Reminder,
        Self::ServerEvent,
        Self::Giveaway,
        Self::Tournament,
        Self::Lottery,
        Self::Schedule,
        Self::TestingEnd,
        Self::SanctionEnd,
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::STAFF.into_iter().chain(Self::SERVER)
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::all().find(|layer| layer.about().key == key)
    }

    pub fn about(self) -> About {
        let (key, icon, label, plural) = match self {
            Self::Meeting => (
                "meeting",
                "calendar",
                "planning_type_meeting",
                "planning_cal_meetings",
            ),
            Self::Call => (
                "call",
                "headphones",
                "planning_type_call",
                "planning_cal_calls",
            ),
            Self::Absence => (
                "absence",
                "sun",
                "planning_type_absence",
                "planning_cal_absences",
            ),
            Self::Task => (
                "task",
                "check-square",
                "planning_type_task",
                "planning_cal_tasks",
            ),
            Self::Coverage => (
                "coverage",
                "alert-triangle",
                "planning_type_coverage",
                "planning_cal_coverage",
            ),
            Self::Voice => ("voice", "mic", "planning_type_voice", "planning_cal_voice"),
            Self::Reminder => (
                "reminder",
                "bell",
                "planning_type_reminder",
                "planning_cal_reminders",
            ),
            Self::ServerEvent => (
                "server_event",
                "megaphone",
                "planning_type_server_event",
                "planning_cal_server_events",
            ),
            Self::Giveaway => (
                "giveaway",
                "gift",
                "planning_type_giveaway",
                "planning_cal_giveaways",
            ),
            Self::Tournament => (
                "tournament",
                "trophy",
                "planning_type_tournament",
                "planning_cal_tournaments",
            ),
            Self::Lottery => (
                "lottery",
                "ticket",
                "planning_type_lottery",
                "planning_cal_lotteries",
            ),
            Self::Schedule => (
                "schedule",
                "send",
                "planning_type_schedule",
                "planning_cal_schedules",
            ),
            Self::TestingEnd => (
                "testing_end",
                "graduation-cap",
                "planning_type_testing_end",
                "planning_cal_testing_end",
            ),
            Self::SanctionEnd => (
                "sanction_end",
                "ban",
                "planning_type_sanction_end",
                "planning_cal_sanction_end",
            ),
        };
        About {
            key,
            icon,
            label,
            plural,
        }
    }

    /// The section whose rights open it; `None` for the settings' own.
    pub fn section(self) -> Option<&'static str> {
        match self {
            Self::ServerEvent => Some("events"),
            Self::Giveaway => Some("giveaways"),
            Self::Tournament => Some("tournaments"),
            Self::Lottery => Some("lottery"),
            Self::TestingEnd => Some("tutoring"),
            Self::SanctionEnd => Some("sanctions"),
            _ => None,
        }
    }

    /// A moment rather than a while: its end is only there to draw it.
    pub fn is_instant(self) -> bool {
        matches!(
            self,
            Self::Task
                | Self::Reminder
                | Self::Giveaway
                | Self::Lottery
                | Self::Schedule
                | Self::TestingEnd
                | Self::SanctionEnd
        )
    }

    /// How long it is drawn when nothing says when it ends.
    fn usual_length(self) -> TimeDelta {
        match self {
            Self::Meeting | Self::ServerEvent | Self::Tournament => TimeDelta::hours(1),
            _ => TimeDelta::minutes(30),
        }
    }
}

pub enum Source<'a> {
    Meeting(&'a Meeting),
    Call(&'a Call),
    Absence(&'a Absence),
    Task(&'a Task),
    Voice(&'a VoiceSession),
    Extra(&'a Extra),
    /// The absents of a day with too many of them.
    Coverage(Vec<String>),
}

pub struct Item<'a> {
    pub layer: Layer,
    pub id: String,
    pub title: String,
    /// Whose it is, for an absence or time spent talking.
    pub who: Option<String>,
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

    pub fn covers(&self, day: NaiveDate, clock: &Clock) -> bool {
        covers(self.start, Some(self.end), day, clock)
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
            id: meeting.id.clone(),
            title: meeting.title.clone(),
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
            id: call.id.clone(),
            title: call.title.clone(),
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
            id: absence.id.clone(),
            title: absence.reason.clone(),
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
            id: task.id.clone(),
            title: task.title.clone(),
            who: None,
            start: at,
            end: end_of(Layer::Task, at, None),
            is_whole_day: false,
            owners: vec![&task.assignee_id],
            source: Source::Task(task),
        }
    }

    fn of_voice(session: &'a VoiceSession, now: DateTime<Utc>) -> Self {
        Self {
            layer: Layer::Voice,
            id: session.id.clone(),
            title: session
                .channel_name
                .as_ref()
                .map_or_else(|| text("planning_type_voice"), |name| format!("#{name}")),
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
            id: extra.id.clone(),
            title: extra.title.clone(),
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

/// Whether what goes from `start` to `end`, or with no end, is on `day`.
pub fn covers(
    start: DateTime<Utc>,
    end: Option<DateTime<Utc>>,
    day: NaiveDate,
    clock: &Clock,
) -> bool {
    let from = clock.midnight(day);
    let to = clock.midnight(day + TimeDelta::days(1));
    start < to && end.is_none_or(|end| end > from || start >= from)
}

/// How many absents make a day worth a warning.
pub fn coverage_threshold(staff: usize) -> usize {
    staff.div_ceil(STAFF_BY_WARNING).max(FEWEST_ABSENTS)
}

/// All the layers over `days`, unsorted.
pub fn all<'a>(
    calendar: &'a Calendar,
    extras: &'a Extras,
    staff: &[&'a Person],
    days: &[NaiveDate],
    clock: &Clock,
) -> Vec<Item<'a>> {
    let mut items: Vec<_> = calendar
        .meetings
        .iter()
        .map(|meeting| Item::of_meeting(meeting, staff))
        .collect();
    items.extend(calendar.calls.iter().map(Item::of_call));
    items.extend(calendar.absences.iter().map(Item::of_absence));
    items.extend(
        calendar
            .tasks
            .iter()
            .filter_map(|task| Some(Item::of_task(task, task.due_date?))),
    );
    items.extend(
        calendar
            .voice_sessions
            .iter()
            .map(|session| Item::of_voice(session, clock.now)),
    );
    items.extend(extras.items.iter().filter_map(Item::of_extra));
    let threshold = coverage_threshold(staff.len());
    items.extend(
        days.iter()
            .filter_map(|day| coverage(extras, *day, threshold, clock)),
    );
    items
}

fn coverage<'a>(
    extras: &Extras,
    day: NaiveDate,
    threshold: usize,
    clock: &Clock,
) -> Option<Item<'a>> {
    let mut names: Vec<String> = extras
        .team_absences
        .iter()
        .filter(|absence| covers(absence.start, absence.end, day, clock))
        .map(|absence| absence.staff_name.clone())
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.len() < threshold {
        return None;
    }
    let start = clock.midnight(day);
    Some(Item {
        layer: Layer::Coverage,
        id: day.to_string(),
        title: text_with(
            "planning_coverage_title",
            &[("count", &names.len().to_string())],
        ),
        who: None,
        start,
        end: start + TimeDelta::minutes(MINUTES_PER_DAY - 1),
        is_whole_day: true,
        owners: Vec::new(),
        source: Source::Coverage(names),
    })
}
