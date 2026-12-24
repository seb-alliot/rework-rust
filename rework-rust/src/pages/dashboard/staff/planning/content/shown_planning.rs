//! The planning read, and what the page draws of it.
use std::collections::HashSet;

use chrono::NaiveDate;
use runique::prelude::*;

use crate::{
    HIDDEN_AT_FIRST, REQUESTS,
    address::{Address, Asked, View},
    answer::{Calendar, Extras, Grades, Person, Superiors, Task},
    clock::Clock,
    details::{self, Details},
    forms::{CallsForm, Choices, Edited, New},
    items::{self, Item, Layer},
    rights::Rights,
    side::{Invite, Side, Today},
    toolbar::{Display, Share, Toolbar},
    views::{List, Month, Scene, StripDay, Team, Week},
};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        forms::form_choices::Choice, page::list_pins::PinLists,
        writing::translated_texts::text_with,
    },
};

#[derive(Serialize)]
pub(crate) struct Content {
    toolbar: Toolbar,
    display: Display,
    invite: Option<Invite>,
    /// How many items the search found.
    found: Option<String>,
    /// The days of the week, on phones.
    strip: Vec<StripDay>,
    /// Whether the week is only a day.
    is_day: bool,
    /// One of these is shown.
    week: Option<Week>,
    team: Option<Team>,
    list: Option<List>,
    month: Option<Month>,
    pub(crate) side: Side,
    pub(crate) open: Option<Details>,
    pub(crate) new: Option<New>,
    edited: Option<Edited>,
    pub(crate) share: Option<Share>,
    pub(crate) calls: Option<CallsForm>,
    poster: Option<Poster>,
}

/// The month in an image: `poster.js` draws it.
#[derive(Serialize)]
struct Poster {
    /// `2026-12`
    month: String,
    reads: String,
    has_giveaways: bool,
}

/// What the page is made from.
pub(crate) struct Planning<'a> {
    pub(crate) rights: Rights,
    pub(super) state: &'a Overview,
    pub(crate) asked: &'a Asked,
    pub(crate) address: &'a Address,
    pub(crate) clock: Clock,
    pub(super) api: &'a str,
    pub(crate) guild_id: &'a str,
    pub(crate) days: &'a [NaiveDate],
    pub(crate) staff: &'a [&'a Person],
    pub(crate) grades: &'a Grades,
    pub(crate) me: Option<&'a Person>,
    pub(crate) chosen: &'a [String],
    pub(super) calendar: &'a Calendar,
    /// The same for everyone, far enough to find the absences to decide.
    pub(super) around: &'a Calendar,
    pub(super) extras: &'a Extras,
    pub(super) today_extras: &'a Extras,
    /// The member's own.
    pub(crate) tasks: &'a [Task],
    pub(crate) requires_approval: bool,
    pub(crate) channels: Vec<Choice>,
    pub(super) link: Option<String>,
    pub(crate) lists: Option<PinLists>,
}

impl<'a> Planning<'a> {
    pub(crate) fn content(mut self, superiors: Superiors, calls: Option<CallsForm>) -> Content {
        let channels = std::mem::take(&mut self.channels);
        let hidden: HashSet<&str> = self
            .asked
            .hide
            .as_deref()
            .unwrap_or(HIDDEN_AT_FIRST)
            .split(',')
            .collect();
        let my_id = self.me.map(|me| me.id.as_str());
        let mut requests: Vec<_> = self
            .around
            .absences
            .iter()
            .filter(|absence| self.rights.decides(absence))
            .map(Item::of_absence)
            .collect();
        requests.sort_by_key(|item| item.start);

        let every = items::all_items(
            self.calendar,
            self.extras,
            self.staff,
            self.days,
            &self.clock,
        );
        let display = self.display(&every, &hidden, requests.len());
        let words = self.asked.words().to_lowercase();
        let items: Vec<_> = every
            .into_iter()
            .filter(|item| self.may_see(item.layer))
            .filter(|item| !hidden.contains(item.layer.about().key))
            .filter(|item| !requests.iter().any(|request| request.key() == item.key()))
            .filter(|item| {
                let who = item.who.as_deref().unwrap_or_default();
                words.is_empty()
                    || format!("{} {who}", item.title)
                        .to_lowercase()
                        .contains(&words)
            })
            .collect();
        let found = (!words.is_empty()).then(|| {
            text_with(
                "planning_search_results",
                &[
                    ("count", &items.len().to_string()),
                    ("q", self.asked.words()),
                ],
            )
        });
        let scene = Scene {
            clock: self.clock,
            address: self.address,
            items,
            requests: &requests,
            shows_requests: !hidden.contains(REQUESTS),
            staff: self.staff,
            chosen: self.chosen,
            me: my_id,
            rights: &self.rights,
            by_person: Asked::is(&self.asked.colors, "person"),
            keeps_weekend: Asked::is(&self.asked.weekend, "always"),
            only: self.asked.only.as_deref().and_then(Layer::named),
        };
        let view = self.address.view;
        let today = self.today();
        let shows_day = Asked::is(&self.asked.side, "day");
        let invite = Invite::among(
            self.around.meetings.iter(),
            my_id,
            self.address,
            &self.clock,
        );
        let edited = self.edited();
        Content {
            toolbar: self.toolbar(),
            display,
            invite,
            found,
            strip: scene.strip(),
            is_day: view == View::Day,
            week: matches!(view, View::Week | View::Day).then(|| scene.week()),
            team: (view == View::Team).then(|| scene.team()),
            list: (view == View::List).then(|| scene.list()),
            month: (view == View::Month).then(|| scene.month()),
            side: Side::of(
                self.address,
                self.tasks,
                requests
                    .iter()
                    .filter_map(|item| scene.request(item))
                    .collect(),
                my_id,
                shows_day.then_some(&today),
            ),
            open: self.open(&channels),
            edited,
            share: self.asked.share.is_some().then(|| Share {
                period: self.period(),
                preview: scene.week(),
                is_empty: scene.items.is_empty(),
                link: self.link.clone(),
                recap: today.recap(),
                exports: format!("{}/absences/export", self.api),
            }),
            calls,
            poster: self.may_see(Layer::ServerEvent).then(|| Poster {
                month: self.address.day.format("%Y-%m").to_string(),
                reads: format!("{}/absences/planning-extras", self.api),
                has_giveaways: self.may_see(Layer::Giveaway),
            }),
            new: New::asked(
                self.asked,
                self.address,
                &self.clock,
                &self.rights,
                Choices {
                    staff: self.staff,
                    me: self.me,
                    superiors,
                    channels,
                },
            ),
        }
    }

    /// The same rights as the page each layer comes from.
    pub(crate) fn may_see(&self, layer: Layer) -> bool {
        match layer.section() {
            Some(section) => self.rights.settings || self.state.may_view(section),
            None => layer != Layer::Schedule || self.rights.settings,
        }
    }

    pub(crate) fn today(&self) -> Today<'a> {
        let (clock, day) = (self.clock, self.clock.today());
        let around = self.around;
        let mut agenda: Vec<_> = around
            .meetings
            .iter()
            .map(|meeting| Item::of_meeting(meeting, self.staff))
            .chain(around.calls.iter().map(Item::of_call))
            .filter(|item| item.covers(day, &clock))
            .chain(self.today_extras.items.iter().filter_map(Item::of_extra))
            .collect();
        agenda.sort_by_key(|item| item.start);
        Today {
            clock,
            address: self.address,
            agenda,
            absents: around
                .absences
                .iter()
                .filter(|absence| absence.status != "REJECTED")
                .filter(|absence| Item::of_absence(absence).covers(day, &clock))
                .collect(),
            tasks: self.tasks,
        }
    }

    pub(crate) fn open(&self, channels: &[Choice]) -> Option<Details> {
        let key = self.asked.open.as_deref()?;
        let (layer, id) = key.split_once(':')?;
        let layer = Layer::named(layer)?;
        let mut details = self.read(layer, id, channels)?;
        details.sheet = matches!(
            layer,
            Layer::Meeting | Layer::Call | Layer::Absence | Layer::Task
        )
        .then(|| self.address.opening(key));
        Some(details)
    }

    pub(crate) fn read(&self, layer: Layer, id: &str, channels: &[Choice]) -> Option<Details> {
        let reader = details::Reader {
            clock: self.clock,
            rights: &self.rights,
            me: self.me.map(|me| me.id.as_str()),
            staff_count: self.staff.len(),
            channels,
            sees_members: self.rights.settings || self.state.may_view("members"),
            lists: self.lists.as_ref(),
            guild_id: self.guild_id,
            address: self.address,
        };
        // A task with no day isn't on the planning.
        let mut tasks = self
            .calendar
            .tasks
            .iter()
            .chain(self.tasks)
            .chain(&self.around.tasks);
        if let Some(task) = tasks.find(|task| layer == Layer::Task && task.id == id) {
            let at = task.due_date.unwrap_or(self.clock.now);
            return Some(reader.read(&Item::of_task(task, at)));
        }
        let read = |calendar: &Calendar, extras: &Extras| {
            items::all_items(calendar, extras, self.staff, self.days, &self.clock)
                .iter()
                .find(|item| item.layer == layer && item.id == id && self.may_see(layer))
                .map(|item| reader.read(item))
        };
        read(self.calendar, self.extras).or_else(|| read(self.around, self.today_extras))
    }

    fn edited(&self) -> Option<Edited> {
        let id = self.asked.edit.as_deref()?;
        let meetings = self.calendar.meetings.iter();
        let meeting = meetings
            .chain(&self.around.meetings)
            .find(|meeting| self.rights.manages_meetings && meeting.id == id)?;
        Some(Edited::of(
            meeting,
            self.address,
            self.guild_id,
            &self.clock,
        ))
    }
}
