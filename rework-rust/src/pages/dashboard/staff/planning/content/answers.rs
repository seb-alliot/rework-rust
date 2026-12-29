//! What the page is made from, asked all at once.

use std::collections::HashSet;

use runique::chrono::NaiveDate;
use runique::prelude::*;

use super::windows::Windows;
use crate::{
    EVERYONE, REQUESTS_FROM, REQUESTS_TO, TASKS,
    address::{Address, Asked, View},
    answer::{
        AbsenceConfig, Calendar, CalendarLink, Calls, Extras, Person, Staff, Superiors, Task, Tasks,
    },
    answer_if_needed, calendar_at,
    clock::Clock,
    forms::CallsForm,
    period_query,
    team_times::{availability, date_polls},
};
use dashboard_frame::{
    layout::page_frame::Overview,
    visit::{member_visit::Visit, server_choices},
};
use guild_absences as absences;
use guild_core::access::Own;
use guild_staff::{self as staff, agenda::call_rights};
use list_pins::PinLists;
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::Choice,
};

/// The staff, and who of them the page is about.
pub(crate) struct People<'a> {
    /// Without those the staff no longer wants.
    pub(crate) active: Vec<&'a Person>,
    /// The member's own record.
    pub(crate) me: Option<&'a Person>,
    /// Those picked in the address; without any, the member alone.
    pub(crate) chosen: Vec<&'a str>,
}

/// What the answers are asked with.
pub(crate) struct Asking<'a> {
    pub(crate) visit: &'a Visit,
    pub(crate) state: &'a Overview,
    pub(crate) asked: &'a Asked,
    pub(crate) address: &'a Address<'a>,
    pub(crate) clock: Clock,
    pub(crate) staff: &'a Staff,
    pub(crate) people: &'a People<'a>,
    pub(crate) days: &'a [NaiveDate],
}

pub(crate) struct Answers {
    pub(crate) calendar: Calendar,
    /// The same for everyone, far enough to find the absences to decide.
    pub(crate) around: Calendar,
    pub(crate) extras: Extras,
    pub(crate) today_extras: Extras,
    /// The member's own.
    pub(crate) tasks: Vec<Task>,
    pub(crate) superiors: Superiors,
    pub(crate) channels: Vec<Choice>,
    pub(crate) creates_calls: bool,
    pub(crate) requires_approval: bool,
    pub(crate) link: Option<CalendarLink>,
    pub(crate) lists: Option<PinLists>,
}

impl<'a> People<'a> {
    pub(crate) fn of(staff: &'a Staff, who: Option<&str>, user_id: &str) -> Self {
        let members = &staff.members;
        let active: Vec<_> = members.iter().filter(|person| person.is_active()).collect();
        let me = members.iter().find(|person| person.user_id == user_id);
        let ids = active.iter().map(|person| person.id.as_str());
        let chosen = match who {
            Some(EVERYONE) => ids.collect(),
            Some(who) => {
                let picked: HashSet<&str> = who.split(',').collect();
                ids.filter(|id| picked.contains(id)).collect()
            }
            None => me
                .or(active.first().copied())
                .map(|person| person.id.as_str())
                .into_iter()
                .collect(),
        };
        Self { active, me, chosen }
    }
}

impl<'a> Asking<'a> {
    /// `None` when the bot doesn't give the calendar.
    pub(crate) async fn answers(&self) -> Option<(Answers, Windows<'a>)> {
        let (asked, address, clock) = (self.asked, self.address, self.clock);
        let (first, last) = (*self.days.first()?, *self.days.last()?);
        let today = clock.today();
        let is_part = asked.part.is_some();
        // The bubble of a new item says nothing of the others.
        let shows_items = !is_part || asked.open.is_some();
        let is_admin = self.visit.member.access.can_manage_settings();
        let has_record = self.people.me.is_some();
        let is_sharing = asked.share.is_some();
        let shows_day = Asked::is(&asked.side, "day");
        let own = || Own(self.visit.member.clone());
        let engine = || self.visit.engine();

        let calendar_path = self.calendar_path(first, last);
        let around_path = format!(
            "/absences/calendar-data{}",
            period_query(&clock, today - REQUESTS_FROM, today + REQUESTS_TO)
        );
        let (
            calendar,
            around,
            extras,
            today_extras,
            tasks,
            superiors,
            (creates_calls, calls),
            config,
            link,
            lists,
            channels,
            polls,
            availability,
        ) = tokio::join!(
            calendar_at(self.visit, &calendar_path),
            answer_if_needed(shows_items, calendar_at(self.visit, &around_path)),
            answer_if_needed(shows_items, self.extras(first, last)),
            answer_if_needed(
                shows_items && (shows_day || is_sharing),
                self.extras(today, today)
            ),
            answer_if_needed(shows_items && has_record, self.tasks()),
            answer_if_needed(
                Asked::is(&asked.new, "absence"),
                read_answer::<Superiors>(absences::read_superiors(engine(), own())),
            ),
            self.calls(),
            answer_if_needed(
                is_admin && !is_part,
                read_answer::<AbsenceConfig>(absences::read_settings(engine(), own())),
            ),
            answer_if_needed(
                is_sharing && has_record,
                read_answer::<CalendarLink>(absences::read_ical_link(engine(), own())),
            ),
            self.lists(),
            self.channels(),
            answer_if_needed(asked.polls.is_some(), async {
                Some(date_polls::shown(self.visit, address, &clock, self.staff).await)
            }),
            answer_if_needed(asked.availability.is_some(), async {
                Some(availability::shown(self.visit, address, &clock, self.staff).await)
            }),
        );
        let answers = Answers {
            calendar: calendar?,
            around: around.unwrap_or_default(),
            extras: extras.unwrap_or_default(),
            today_extras: today_extras.unwrap_or_default(),
            tasks: tasks.unwrap_or_default().tasks,
            superiors: superiors.unwrap_or_default(),
            channels,
            creates_calls,
            requires_approval: config.is_some_and(|config| config.requires_approval()),
            link,
            lists,
        };
        let windows = Windows {
            calls,
            polls,
            availability,
        };
        Some((answers, windows))
    }

    /// That of the people picked, or of the whole staff.
    fn calendar_path(&self, first: NaiveDate, last: NaiveDate) -> String {
        let period = period_query(&self.clock, first, last);
        let chosen = &self.people.chosen;
        let is_whole = self.address.view == View::Team || chosen.len() >= self.people.active.len();
        if is_whole || chosen.is_empty() {
            format!("/absences/calendar-data{period}")
        } else {
            let ids = chosen.join(",");
            format!("/absences/calendar-data{period}&staffIds={ids}")
        }
    }

    async fn extras(&self, first: NaiveDate, last: NaiveDate) -> Option<Extras> {
        let period = period_query(&self.clock, first, last);
        read_answer(async {
            let member = Own(self.visit.member.clone());
            let query = query_in(&format!("/absences/planning-extras{period}"))?;
            absences::read_extras(self.visit.engine(), member, query).await
        })
        .await
    }

    async fn tasks(&self) -> Option<Tasks> {
        let id = self.people.me.map_or("", |me| &me.id);
        read_answer(async {
            let query = query_in(&format!("/tasks?assigneeId={id}"))?;
            let member = self.visit.member.clone();
            staff::agenda::tasks::read(self.visit.engine(), member, query).await
        })
        .await
    }

    /// The doing lists, for the sheet of a task.
    async fn lists(&self) -> Option<PinLists> {
        let open = self.asked.open.as_deref()?;
        if !open.starts_with("task:") {
            return None;
        }
        PinLists::load(self.visit, self.state, TASKS).await
    }

    async fn channels(&self) -> Vec<Choice> {
        if !Asked::is(&self.asked.new, "call") && self.asked.open.is_none() {
            return Vec::new();
        }
        let (voice, written) = tokio::join!(
            server_choices::voice_channels(self.visit),
            server_choices::writable_channels(self.visit),
        );
        let mut channels = voice.unwrap_or_default();
        channels.extend(written.unwrap_or_default());
        channels
    }

    /// Whether the member may plan a call, and the form of who may.
    async fn calls(&self) -> (bool, Option<CallsForm>) {
        let visit = self.visit;
        let calls = call_rights::read(visit.engine(), visit.member.clone());
        let Some(calls) = read_answer::<Calls>(calls).await else {
            return (true, None);
        };
        if self.asked.calls.is_none() || !visit.member.access.can_manage_settings() {
            return (calls.can_create, None);
        }
        let ids = &calls.config.allowed_user_ids;
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let (roles, members) = tokio::join!(
            server_choices::roles(visit),
            named_members::members(visit, &ids),
        );
        let roles = roles.unwrap_or_default();
        let form = CallsForm::of(calls.config, roles, &members, self.address);
        (calls.can_create, Some(form))
    }
}
