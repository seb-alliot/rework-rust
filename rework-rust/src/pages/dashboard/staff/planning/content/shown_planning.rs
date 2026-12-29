//! The planning read, and what the page draws of it.
use std::collections::HashSet;

use runique::chrono::NaiveDate;
use runique::prelude::*;

use super::{
    Answers,
    windows::{Poster, Windows},
};
use crate::{
    HIDDEN_AT_FIRST, REQUESTS,
    address::{Address, Asked, View},
    answer::{Grades, Person},
    clock::Clock,
    details::Details,
    forms::{Choices, Edited, New},
    items::{self, DayBounds, Item, Layer},
    rights::Rights,
    side::{Invite, Side, Today},
    toolbar::{Display, Share, Toolbar},
    views::{List, Month, Scene, StripDay, Team, Week},
};
use dashboard_frame::layout::page_frame::Overview;
use tools::writing::translated_texts::text_with;

#[derive(Serialize)]
pub(crate) struct Content<'a> {
    toolbar: Toolbar<'a>,
    display: Display<'a>,
    invite: Option<Invite<'a>>,
    /// How many items the search found.
    found: Option<String>,
    /// The days of the week, on phones.
    strip: Vec<StripDay>,
    /// Whether the week is only a day.
    is_day: bool,
    /// One of these is shown.
    week: Option<Week<'a>>,
    team: Option<Team<'a>>,
    list: Option<List<'a>>,
    month: Option<Month<'a>>,
    side: Side<'a>,
    open: Option<Details<'a>>,
    new: Option<New<'a>>,
    edited: Option<Edited<'a>>,
    share: Option<Share<'a>>,
    #[serde(flatten)]
    windows: Windows<'a>,
    poster: Option<Poster>,
}

/// What `planning_part.html` reads of it.
#[derive(Serialize)]
pub(crate) struct Bubble<'a> {
    open: Option<Details<'a>>,
    new: Option<New<'a>>,
}

/// What the page is made from.
pub(crate) struct Planning<'a> {
    pub(crate) rights: &'a Rights<'a>,
    pub(crate) state: &'a Overview,
    pub(crate) asked: &'a Asked,
    pub(crate) address: &'a Address<'a>,
    pub(crate) clock: Clock,
    pub(crate) api: &'a str,
    pub(crate) guild_id: &'a str,
    pub(crate) days: &'a [NaiveDate],
    pub(crate) staff: &'a [&'a Person],
    pub(crate) grades: &'a Grades,
    pub(crate) me: Option<&'a Person>,
    pub(crate) chosen: &'a [&'a str],
    pub(crate) answers: &'a Answers,
}

impl<'a> Planning<'a> {
    /// The absences the member may decide, by start.
    fn requests(&self) -> Vec<Item<'a>> {
        let mut requests: Vec<_> = self
            .answers
            .around
            .absences
            .iter()
            .filter(|absence| self.rights.decides(absence))
            .map(Item::of_absence)
            .collect();
        requests.sort_by_key(|item| item.start);
        requests
    }

    /// Those of `every` the page draws: neither hidden, nor left to decide, and with
    /// what is searched in them.
    fn items_kept(
        &self,
        every: Vec<Item<'a>>,
        hidden: &HashSet<&str>,
        requests: &[Item],
    ) -> Vec<Item<'a>> {
        let words = self.asked.words().to_lowercase();
        let asked: HashSet<&str> = requests.iter().map(|request| &*request.id).collect();
        let is_searched = |item: &Item| {
            let who = item.who.as_deref().unwrap_or_default();
            words.is_empty()
                || format!("{} {who}", item.title)
                    .to_lowercase()
                    .contains(&words)
        };
        every
            .into_iter()
            .filter(|item| self.may_see(item.layer))
            .filter(|item| !hidden.contains(item.layer.about().key))
            .filter(|item| item.layer != Layer::Absence || !asked.contains(&*item.id))
            .filter(is_searched)
            .collect()
    }

    pub(crate) fn content(&'a self, windows: Windows<'a>) -> Content<'a> {
        let hidden = self.asked.hide.as_deref().unwrap_or(HIDDEN_AT_FIRST);
        let hidden: HashSet<&str> = hidden.split(',').collect();
        let my_id = self.me.map(|me| me.id.as_str());
        let requests = self.requests();
        let (calendar, extras) = (&self.answers.calendar, &self.answers.extras);
        let every: Vec<_> =
            items::all_items(calendar, extras, self.staff, self.days, &self.clock).collect();
        let display = self.display(&every, &hidden, requests.len());
        let items = self.items_kept(every, &hidden, &requests);
        let found = Some(self.asked.words()).filter(|words| !words.is_empty());
        let found = found.map(|words| {
            let count = items.len().to_string();
            text_with(
                "planning_search_results",
                &[("count", &count), ("q", words)],
            )
        });
        let scene = Scene {
            clock: self.clock,
            address: self.address,
            items,
            requests,
            shows_requests: !hidden.contains(REQUESTS),
            staff: self.staff,
            chosen: self.chosen,
            me: my_id,
            rights: self.rights,
            by_person: Asked::is(&self.asked.colors, "person"),
            keeps_weekend: Asked::is(&self.asked.weekend, "always"),
            only: self.asked.only.as_deref().and_then(Layer::named),
        };
        let view = self.address.view;
        let shows_day = Asked::is(&self.asked.side, "day");
        let is_shared = self.asked.share.is_some();
        let today = (shows_day || is_shared).then(|| self.today());
        let asks = scene.requests.iter();
        Content {
            toolbar: self.toolbar(),
            display,
            invite: Invite::among(
                self.answers.around.meetings.iter(),
                my_id,
                self.address,
                &self.clock,
            ),
            found,
            strip: scene.strip(),
            is_day: view == View::Day,
            week: matches!(view, View::Week | View::Day).then(|| scene.week()),
            team: (view == View::Team).then(|| scene.team()),
            list: (view == View::List).then(|| scene.list()),
            month: (view == View::Month).then(|| scene.month()),
            side: Side::of(
                self.address,
                &self.answers.tasks,
                asks.filter_map(|item| scene.request(item)).collect(),
                my_id,
                today.as_ref().filter(|_| shows_day),
            ),
            open: self.open(),
            edited: self.edited(),
            share: today
                .as_ref()
                .filter(|_| is_shared)
                .map(|today| self.share(&scene, today)),
            windows,
            poster: self.may_see(Layer::ServerEvent).then(|| Poster {
                month: self.address.day.format("%Y-%m").to_string(),
                reads: format!("{}/absences/planning-extras", self.api),
                has_giveaways: self.may_see(Layer::Giveaway),
            }),
            new: self.new_item(),
        }
    }

    /// What a bubble over the page shows, without the page.
    pub(crate) fn bubble(&'a self) -> Bubble<'a> {
        let new = self.new_item();
        Bubble {
            open: if new.is_none() { self.open() } else { None },
            new,
        }
    }

    fn share(&self, scene: &Scene<'a>, today: &Today) -> Share<'a> {
        Share {
            period: self.period(),
            preview: scene.week(),
            is_empty: scene.items.is_empty(),
            link: self.answers.link.as_ref().map(|link| link.path.as_str()),
            recap: today.recap(),
            exports: format!("{}/absences/export", self.api),
        }
    }

    fn new_item(&self) -> Option<New<'a>> {
        let choices = Choices {
            staff: self.staff,
            me: self.me,
            superiors: &self.answers.superiors.superiors,
            channels: &self.answers.channels,
        };
        New::asked(self.asked, self.address, &self.clock, self.rights, choices)
    }

    /// The same rights as the page each layer comes from.
    pub(crate) fn may_see(&self, layer: Layer) -> bool {
        match layer.section() {
            Some(section) => self.rights.settings || self.state.may_view(section),
            None => layer != Layer::Schedule || self.rights.settings,
        }
    }

    fn today(&self) -> Today<'a> {
        let (clock, day) = (self.clock, self.clock.today());
        let around = &self.answers.around;
        let whole = DayBounds::of(day, &clock);
        let mut agenda: Vec<_> = around
            .meetings
            .iter()
            .map(|meeting| Item::of_meeting(meeting, self.staff))
            .chain(around.calls.iter().map(Item::of_call))
            .filter(|item| item.covers(&whole))
            .chain(
                self.answers
                    .today_extras
                    .items
                    .iter()
                    .filter_map(Item::of_extra),
            )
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
                .filter(|absence| Item::of_absence(absence).covers(&whole))
                .collect(),
            tasks: &self.answers.tasks,
        }
    }
}
