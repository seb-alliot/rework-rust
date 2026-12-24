//! `/dashboard/{guild_id}/planning`: the staff's week, with its meetings, calls,
//! absences and tasks, over what the rest of the server has at a date. Hours are
//! the server's. The address holds what is shown (`address.rs`).
mod address;
mod answer;
pub mod clock;
mod details;
mod forms;
mod items;
mod side;
mod texts;
mod views;
mod writes;

use std::collections::HashSet;

use chrono::{Datelike, Months, NaiveDate, SecondsFormat, TimeDelta};
use runique::{
    axum::{extract::rejection::QueryRejection, http::Uri},
    http::request::Request as Page,
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::absences;
use crate::guild::access::Own;
use crate::guild::staff;
use crate::guild::staff::call_rights;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        form_choices::{self, Choice},
        htmx_forms::is_from_htmx,
        list_pins::PinLists,
        measures::PageTab,
        member_visit::{Visit, render_page},
        menu_items::MenuItem,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use address::{Address, Asked, View};
use answer::{
    Absence, AbsenceConfig, Calendar, CalendarLink, Calls, Extras, Grades, Person, Staff,
    Superiors, Task, Tasks,
};
use clock::{Clock, long_day, month_and_year, short_day};
use details::{DEEDS, Details};
use forms::{CallsForm, Choices, Edited, New};
use items::{Item, Layer, coverage_threshold};
use side::{Invite, Side, Today};
use views::{List, Month, Scene, StripDay, Team, Week, days_shown, person_color};

pub use writes::{
    add_absence, add_call, add_meeting, add_pin, add_reminder, add_reminder_about,
    add_server_event, add_task, answer_meeting, change_approval, change_call_rights,
    change_meeting, excuse_from_meeting, move_call, move_meeting, move_task, remove_absence,
    remove_call, remove_meeting, remove_pin, remove_reminder, remove_task, set_absence_status,
    set_meeting_status, set_task_status, undate_task,
};

const TEMPLATE: &str = "pages/dashboard/staff/planning.html";
/// What the buttons and the forms change, for htmx.
const CONTENT: &str = "pages/dashboard/staff/_planning_content.html";
/// What a bubble shows.
const PART: &str = "pages/dashboard/staff/planning_part.html";
/// What the templates call the page.
const NAME: &str = "planning";
const PATH: &str = "/planning";
const MODULE: &str = "absences";
const MEETINGS: &str = "meetings";
const TASKS: &str = "tasks";
/// `who` for the whole staff.
const EVERYONE: &str = "all";
/// The absences to decide, among the layers of `hide`.
const REQUESTS: &str = "pending";
/// What isn't shown until the member asks for it.
const HIDDEN_AT_FIRST: &str = "voice";
/// How far the absences left to decide are looked for.
const REQUESTS_FROM: TimeDelta = TimeDelta::days(30);
const REQUESTS_TO: TimeDelta = TimeDelta::days(180);

/// What `pages/dashboard/staff/_planning_content.html` shows.
#[derive(Serialize)]
struct PlanningPage {
    is_off: bool,
    modules: String,
    /// The page once what is over it closes.
    here: String,
    /// The address the writes are under.
    writes: String,
    /// The server's API: the forms and the files read there.
    api: String,
    zone: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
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
    side: Side,
    open: Option<Details>,
    new: Option<New>,
    edited: Option<Edited>,
    share: Option<Share>,
    calls: Option<CallsForm>,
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

#[derive(Serialize)]
struct Toolbar {
    period: String,
    /// What the field that jumps to a day holds.
    day: String,
    day_fields: Vec<(&'static str, String)>,
    previous: String,
    next: String,
    /// `None` when today is shown.
    today: Option<String>,
    views: Vec<PageTab>,
    phone_views: Vec<PageTab>,
    search: String,
    search_fields: Vec<(&'static str, String)>,
    new: String,
    share: String,
    settings: Vec<MenuItem>,
}

/// The layers and the people, to show or to hide.
#[derive(Serialize)]
struct Display {
    fields: Vec<(&'static str, String)>,
    requests: LayerPick,
    staff: Vec<LayerPick>,
    server: Vec<LayerPick>,
    grades: Vec<GradePick>,
    /// For who is in the staff.
    only_me: Option<String>,
    everyone: String,
}

#[derive(Serialize)]
struct LayerPick {
    key: &'static str,
    label: String,
    count: usize,
    is_shown: bool,
    hint: String,
}

#[derive(Serialize)]
struct GradePick {
    name: String,
    people: Vec<PersonPick>,
}

#[derive(Serialize)]
struct PersonPick {
    id: String,
    name: String,
    avatar: Option<String>,
    color: String,
    is_shown: bool,
}

#[derive(Serialize)]
struct Share {
    period: String,
    preview: Week,
    is_empty: bool,
    /// Where another calendar reads the member's; only for the staff.
    link: Option<String>,
    recap: String,
    /// Where the absences and the notes are read.
    exports: String,
}

/// What the member may do here.
struct Rights {
    settings: bool,
    manages_meetings: bool,
    moderates_meetings: bool,
    moderates_absences: bool,
    creates_calls: bool,
    creates_events: bool,
    user_id: String,
}

impl Rights {
    fn of(visit: &Visit, state: &Overview, creates_calls: bool) -> Self {
        let settings = visit.member.access.can_manage_settings();
        let manages_meetings = settings || state.may_configure(MEETINGS);
        Self {
            settings,
            manages_meetings,
            moderates_meetings: manages_meetings || state.may_moderate(MEETINGS),
            moderates_absences: settings
                || state.may_configure(MODULE)
                || state.may_moderate(MODULE),
            creates_calls,
            creates_events: settings && state.may_view("events"),
            user_id: visit.member.session.user_id.clone(),
        }
    }

    /// Whether the member may accept or refuse it: a moderator, or the superior
    /// it was sent to.
    fn decides(&self, absence: &Absence) -> bool {
        let is_new = absence.status == "PENDING";
        let is_open = is_new || absence.status == "ACKNOWLEDGED";
        (self.moderates_absences && is_open)
            || (is_new && absence.superior_user_id.as_deref() == Some(&self.user_id))
    }
}

/// What `answer` gives, only waited for when it is needed.
async fn if_needed<T>(is_needed: bool, answer: impl Future<Output = Option<T>>) -> Option<T> {
    if is_needed { answer.await } else { None }
}

/// The calendar of `path`.
async fn calendar_at(visit: &Visit, path: &str) -> Option<Calendar> {
    read_answer(async {
        let member = Own(visit.member.clone());
        absences::read_calendar(visit.engine(), member, query_in(path)?).await
    })
    .await
}

pub async fn planning(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(mut asked) = asked.unwrap_or_default();
    asked.tab = request.get_path("tab").map(str::to_owned);
    let Some((shell, page)) = load(&engine, &visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if asked.part.is_some() {
        render_page(request, PART, None, NAME, &page)
    } else if is_from_htmx(&request.headers) {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// What the address the browser is at asks for: a write is answered with it.
fn asked_from(headers: &HeaderMap) -> Asked {
    let address = headers
        .get("hx-current-url")
        .and_then(|address| address.to_str().ok())
        .and_then(|address| address.parse::<Uri>().ok());
    let Some(address) = address else {
        return Asked::default();
    };
    let mut asked = Query::<Asked>::try_from_uri(&address)
        .map(|Query(asked)| asked)
        .unwrap_or_default();
    let tab = address.path().split_once(PATH).map(|(_, tab)| tab);
    asked.tab = tab.and_then(|tab| tab.strip_prefix('/')).map(str::to_owned);
    asked
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, PlanningPage)>, Failure> {
    let (shell, staff, grades, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Staff>(staff::members::read(visit.engine(), visit.member.clone())),
        read_answer::<Grades>(staff::roles::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let clock = Clock {
        zone: zone?,
        now: Utc::now(),
    };
    let address = Address::of(link_to(visit.guild_id(), PATH), asked, clock.today());
    let is_off = state.is_off(MODULE);
    let content = if is_off {
        None
    } else {
        let (staff, grades) = (staff.unwrap_or_default(), grades.unwrap_or_default());
        content(visit, &state, asked, &address, clock, &staff, &grades).await
    };
    let page = PlanningPage {
        is_off,
        modules: link_to(visit.guild_id(), "/modules"),
        here: address.here(),
        writes: address.to(""),
        api: api_of(visit),
        zone: clock.zone.name().to_owned(),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

/// Where the script and the forms read, without writing.
fn api_of(visit: &Visit) -> String {
    format!("/api/dashboard/guilds/{}", visit.guild_id())
}

/// `?start=…&end=…`, from the first day to the end of the last one.
fn range(clock: &Clock, first: NaiveDate, last: NaiveDate) -> String {
    let written = |at: DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Millis, true);
    let end = clock.midnight(last + TimeDelta::days(1)) - TimeDelta::milliseconds(1);
    format!(
        "?start={}&end={}",
        written(clock.midnight(first)),
        written(end)
    )
}

/// `None` when the bot doesn't give the calendar.
async fn content(
    visit: &Visit,
    state: &Overview,
    asked: &Asked,
    address: &Address,
    clock: Clock,
    staff: &Staff,
    grades: &Grades,
) -> Option<Content> {
    let active: Vec<&Person> = staff
        .members
        .iter()
        .filter(|person| person.is_active())
        .collect();
    let user_id = visit.member.session.user_id.as_str();
    let me = staff
        .members
        .iter()
        .find(|person| person.user_id == user_id);
    let my_id = me.map(|me| me.id.as_str());
    let chosen = chosen(asked.who.as_deref(), &active, me);

    let is_admin = visit.member.access.can_manage_settings();
    let days = days_shown(address.view, address.day);
    let (first, last) = (*days.first()?, *days.last()?);
    let today = clock.today();
    let picks_people = address.view != View::Team && chosen.len() < active.len();
    let shown = range(&clock, first, last);
    let shown_path = if picks_people && !chosen.is_empty() {
        format!(
            "/absences/calendar-data{shown}&staffIds={}",
            chosen.join(",")
        )
    } else {
        format!("/absences/calendar-data{shown}")
    };
    let around = range(&clock, today - REQUESTS_FROM, today + REQUESTS_TO);
    let around_path = format!("/absences/calendar-data{around}");
    let extras_path = format!("/absences/planning-extras{shown}");
    let today_path = format!("/absences/planning-extras{}", range(&clock, today, today));
    let tasks_path = format!("/tasks?assigneeId={}", my_id.unwrap_or_default());

    let is_sharing = asked.share.is_some();
    let shows_day = Asked::is(&asked.side, "day");
    let adds_absence = Asked::is(&asked.new, "absence");
    let adds_call = Asked::is(&asked.new, "call");
    let sets_calls = is_admin && asked.calls.is_some();
    let needs_channels = adds_call || asked.open.is_some();
    let opens_task = asked
        .open
        .as_deref()
        .is_some_and(|key| key.starts_with("task:"));
    let (calendar, around, extras, today_extras, tasks, superiors, calls, config, link, lists) = tokio::join!(
        calendar_at(visit, &shown_path),
        calendar_at(visit, &around_path),
        read_answer::<Extras>(async {
            absences::read_extras(
                visit.engine(),
                Own(visit.member.clone()),
                query_in(&extras_path)?,
            )
            .await
        }),
        if_needed(
            shows_day || is_sharing,
            read_answer::<Extras>(async {
                absences::read_extras(
                    visit.engine(),
                    Own(visit.member.clone()),
                    query_in(&today_path)?,
                )
                .await
            })
        ),
        if_needed(
            me.is_some(),
            read_answer::<Tasks>(async {
                staff::tasks::read(visit.engine(), visit.member.clone(), query_in(&tasks_path)?)
                    .await
            }),
        ),
        if_needed(
            adds_absence,
            read_answer::<Superiors>(absences::read_superiors(
                visit.engine(),
                Own(visit.member.clone())
            ))
        ),
        read_answer::<Calls>(call_rights::read(visit.engine(), visit.member.clone())),
        if_needed(
            is_admin,
            read_answer::<AbsenceConfig>(absences::read_settings(
                visit.engine(),
                Own(visit.member.clone()),
            )),
        ),
        if_needed(
            is_sharing && me.is_some(),
            read_answer::<CalendarLink>(absences::read_ical_link(
                visit.engine(),
                Own(visit.member.clone()),
            )),
        ),
        async {
            if !opens_task {
                return None;
            }
            PinLists::load(visit, state, TASKS).await
        },
    );
    let channels = async {
        if !needs_channels {
            return Vec::new();
        }
        let (voice, written) = tokio::join!(
            form_choices::voice_channels(visit),
            form_choices::writable_channels(visit),
        );
        let voice: Vec<Choice> = voice.unwrap_or_default();
        voice
            .into_iter()
            .chain(written.unwrap_or_default())
            .collect()
    };
    let calls_form = async {
        let rights = &calls.as_ref().filter(|_| sets_calls)?.config;
        let ids: Vec<&str> = rights.allowed_user_ids.iter().map(String::as_str).collect();
        let (roles, members) = tokio::join!(
            form_choices::roles(visit),
            form_choices::members(visit, &ids),
        );
        let names = members
            .into_iter()
            .map(|(id, member)| (id, member.display_name))
            .collect();
        Some(CallsForm::of(
            rights,
            roles.unwrap_or_default(),
            &names,
            address,
        ))
    };
    let (channels, calls_form) = tokio::join!(channels, calls_form);

    let calendar = calendar?;
    let (around, extras) = (around.unwrap_or_default(), extras.unwrap_or_default());
    let today_extras = today_extras.unwrap_or_default();
    let tasks = tasks.unwrap_or_default().tasks;
    let creates_calls = calls.as_ref().is_none_or(|calls| calls.can_create);
    let api = api_of(visit);
    let planning = Planning {
        rights: Rights::of(visit, state, creates_calls),
        state,
        asked,
        address,
        clock,
        api: &api,
        guild_id: visit.guild_id(),
        days: &days,
        staff: &active,
        grades,
        me,
        chosen: &chosen,
        calendar: &calendar,
        around: &around,
        extras: &extras,
        today_extras: &today_extras,
        tasks: &tasks,
        requires_approval: config.is_some_and(|config| config.requires_approval()),
        channels,
        link: link.map(|link| link.path),
        lists,
    };
    Some(planning.content(superiors.unwrap_or_default(), calls_form))
}

/// Those picked in the address; without any, the member alone.
fn chosen(who: Option<&str>, staff: &[&Person], me: Option<&Person>) -> Vec<String> {
    let ids = |people: &mut dyn Iterator<Item = &&Person>| -> Vec<String> {
        people.map(|person| person.id.clone()).collect()
    };
    match who {
        Some(EVERYONE) => ids(&mut staff.iter()),
        Some(who) => {
            let picked: HashSet<&str> = who.split(',').collect();
            ids(&mut staff
                .iter()
                .filter(|person| picked.contains(person.id.as_str())))
        }
        None => me
            .or(staff.first().copied())
            .map(|person| person.id.clone())
            .into_iter()
            .collect(),
    }
}

/// What the page is made from.
struct Planning<'a> {
    rights: Rights,
    state: &'a Overview,
    asked: &'a Asked,
    address: &'a Address,
    clock: Clock,
    api: &'a str,
    guild_id: &'a str,
    days: &'a [NaiveDate],
    staff: &'a [&'a Person],
    grades: &'a Grades,
    me: Option<&'a Person>,
    chosen: &'a [String],
    calendar: &'a Calendar,
    /// The same for everyone, far enough to find the absences to decide.
    around: &'a Calendar,
    extras: &'a Extras,
    today_extras: &'a Extras,
    /// The member's own.
    tasks: &'a [Task],
    requires_approval: bool,
    channels: Vec<Choice>,
    link: Option<String>,
    lists: Option<PinLists>,
}

impl<'a> Planning<'a> {
    fn content(mut self, superiors: Superiors, calls: Option<CallsForm>) -> Content {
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

        let every = items::all(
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
    fn may_see(&self, layer: Layer) -> bool {
        match layer.section() {
            Some(section) => self.rights.settings || self.state.may_view(section),
            None => layer != Layer::Schedule || self.rights.settings,
        }
    }

    fn today(&self) -> Today<'a> {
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

    fn open(&self, channels: &[Choice]) -> Option<Details> {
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

    fn read(&self, layer: Layer, id: &str, channels: &[Choice]) -> Option<Details> {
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
            items::all(calendar, extras, self.staff, self.days, &self.clock)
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

    fn period(&self) -> String {
        let (first, last) = (self.days[0], self.days[self.days.len() - 1]);
        match self.address.view {
            View::Day | View::Team => long_day(self.address.day),
            View::Month => month_and_year(self.address.day),
            View::Week | View::List => {
                let days = format!("{} – {}", short_day(first), short_day(last));
                if last.year() == self.clock.today().year() {
                    days
                } else {
                    format!("{days} {}", last.year())
                }
            }
        }
    }

    fn toolbar(&self) -> Toolbar {
        let (address, day) = (self.address, self.address.day);
        let one = Months::new(1);
        let (previous, next) = match address.view {
            View::Day | View::Team => (day - TimeDelta::days(1), day + TimeDelta::days(1)),
            View::Month => (
                day.checked_sub_months(one).unwrap_or(day),
                day.checked_add_months(one).unwrap_or(day),
            ),
            View::Week | View::List => (day - TimeDelta::days(7), day + TimeDelta::days(7)),
        };
        let today = self.clock.today();
        let shows_today = match address.view {
            View::Day | View::Team => day == today,
            View::Month => (day.year(), day.month()) == (today.year(), today.month()),
            View::Week | View::List => self.days.contains(&today),
        };
        let tab = |(view, key, label, icon): &(View, &str, &str, &'static str)| PageTab {
            label: text(label),
            icon,
            href: address.with(&[("view", key)]),
            active: *view == address.view,
        };
        Toolbar {
            period: self.period(),
            day: day.to_string(),
            day_fields: address.fields_without(&["date"]),
            previous: address.at_day(previous),
            next: address.at_day(next),
            today: (!shows_today).then(|| address.with(&[("date", "")])),
            views: View::ALL.iter().map(tab).collect(),
            phone_views: View::ON_PHONES.iter().map(tab).collect(),
            search: self.asked.words().to_owned(),
            search_fields: address.fields_without(&["q"]),
            new: address.with(&[("new", self.asked.first_kind())]),
            share: address.with(&[("share", "1")]),
            settings: self.settings(),
        }
    }

    fn settings(&self) -> Vec<MenuItem> {
        let address = self.address;
        let link = |label: &str, icon: &'static str, href: String| MenuItem {
            label: text(label),
            icon,
            href,
            ..MenuItem::default()
        };
        let mut menu = vec![
            if Asked::is(&self.asked.colors, "person") {
                let href = address.with(&[("colors", "layer")]);
                link("planning_color_by_type", "palette", href)
            } else {
                let href = address.with(&[("colors", "person")]);
                link("planning_color_by_person", "palette", href)
            },
            if Asked::is(&self.asked.weekend, "always") {
                let href = address.with(&[("weekend", "auto")]);
                link("planning_weekend_auto", "calendar-days", href)
            } else {
                let href = address.with(&[("weekend", "always")]);
                link("planning_weekend_always", "calendar-days", href)
            },
        ];
        if self.may_see(Layer::ServerEvent) {
            menu.push(MenuItem {
                description: text("event_poster_menu_desc"),
                opens: "plan-poster",
                ..link("event_poster_menu", "image", String::new())
            });
        }
        if self.rights.settings {
            menu.push(MenuItem {
                description: text("planning_call_perms_tooltip"),
                ..link(
                    "planning_call_perms_btn",
                    "shield",
                    address.with(&[("calls", "1")]),
                )
            });
            let (label, approval) = if self.requires_approval {
                ("planning_absence_approval_off", "/absences/approval/off")
            } else {
                ("planning_absence_approval_on", "/absences/approval/on")
            };
            menu.push(MenuItem {
                description: text("planning_absence_approval_desc"),
                sends: address.to(approval),
                form: DEEDS,
                ..link(label, "check-circle", String::new())
            });
        }
        menu
    }

    fn display(&self, every: &[Item], hidden: &HashSet<&str>, requests: usize) -> Display {
        let pick = |layer: &Layer| {
            let about = layer.about();
            LayerPick {
                key: about.key,
                label: text(about.plural),
                count: every.iter().filter(|item| item.layer == *layer).count(),
                is_shown: !hidden.contains(about.key),
                hint: if *layer == Layer::Coverage {
                    let count = coverage_threshold(self.staff.len()).to_string();
                    text_with("planning_coverage_hint", &[("count", &count)])
                } else {
                    String::new()
                },
            }
        };
        let address = self.address;
        let is_everyone = self.chosen.len() == self.staff.len();
        Display {
            fields: address.fields_without(&["hide", "who"]),
            requests: LayerPick {
                key: REQUESTS,
                label: text("planning_layer_pending"),
                count: requests,
                is_shown: !hidden.contains(REQUESTS),
                hint: String::new(),
            },
            staff: Layer::STAFF.iter().map(pick).collect(),
            server: Layer::SERVER
                .iter()
                .filter(|layer| self.may_see(**layer))
                .map(pick)
                .collect(),
            grades: self.grade_picks(),
            only_me: self
                .me
                .filter(|_| is_everyone || self.chosen.len() != 1)
                .map(|me| address.with(&[("who", &me.id)])),
            everyone: address.with(&[("who", EVERYONE)]),
        }
    }

    /// The staff by grade, the highest first.
    fn grade_picks(&self) -> Vec<GradePick> {
        let by_person = Asked::is(&self.asked.colors, "person");
        let mut picks: Vec<(i64, GradePick)> = Vec::new();
        for (index, person) in self.staff.iter().enumerate() {
            let pick = PersonPick {
                id: person.id.clone(),
                name: person.name(),
                avatar: person.avatar_url.clone(),
                color: if by_person {
                    person_color(index)
                } else {
                    String::new()
                },
                is_shown: self.chosen.contains(&person.id),
            };
            let grade = person.grade.as_deref().filter(|grade| !grade.is_empty());
            let name = grade.map_or_else(|| text("planning_no_grade"), str::to_owned);
            if let Some((_, known)) = picks.iter_mut().find(|(_, known)| known.name == name) {
                known.people.push(pick);
                continue;
            }
            let rank = self
                .grades
                .roles
                .iter()
                .find(|role| role.name == name)
                .map_or(i64::MAX, |role| role.sort_order);
            let people = vec![pick];
            picks.push((rank, GradePick { name, people }));
        }
        picks.sort_by(|(rank, a), (other, b)| rank.cmp(other).then_with(|| a.name.cmp(&b.name)));
        picks.into_iter().map(|(_, pick)| pick).collect()
    }
}
