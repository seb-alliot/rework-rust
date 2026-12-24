//! The planning drawn: the week and its hours, the team over a day, the list,
//! the month.
use chrono::{Datelike, NaiveDate, NaiveTime, TimeDelta};
use runique::prelude::*;

use super::{
    Rights,
    address::{Address, View},
    answer::{Meeting, Person},
    clock::{Clock, MINUTES_PER_DAY, is_weekend, long_day, monday_of, short_day, short_weekday},
    items::{Item, Layer, Source},
};
use crate::pages::dashboard::shared::{
    measures::PageTab,
    translated_texts::{text, text_with},
};

const DAYS_PER_WEEK: i64 = 7;
const MINUTES_PER_HOUR: i64 = 60;
/// The least room a block takes: its title has to fit.
const SHORTEST_BLOCK: i64 = 20;
/// The hours the team's day shows, unless something is out of them.
const TEAM_HOURS: (i64, i64) = (8, 23);
/// When a thing added to a day starts, until its form says otherwise.
const USUAL_START: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
/// What a day of the month lists before `+3`.
const MOST_IN_MONTH: usize = 4;
/// The colors of `planning.css` for the staff.
const PERSON_COLORS: usize = 8;

/// The layers the list may keep alone.
const LIST_LAYERS: [(Layer, &str); 4] = [
    (Layer::Meeting, "pl_tab_meetings"),
    (Layer::Absence, "pl_tab_absences"),
    (Layer::Call, "pl_tab_calls"),
    (Layer::Task, "pl_tab_tasks"),
];

/// What the views draw.
pub struct Scene<'a> {
    pub clock: Clock,
    pub address: &'a Address,
    /// Without the absences left to decide.
    pub items: Vec<Item<'a>>,
    /// The absences the member may decide.
    pub requests: &'a [Item<'a>],
    pub shows_requests: bool,
    pub staff: &'a [&'a Person],
    pub chosen: &'a [String],
    /// The member's own record.
    pub me: Option<&'a str>,
    pub rights: &'a Rights,
    pub by_person: bool,
    pub keeps_weekend: bool,
    pub only: Option<Layer>,
}

/// Something on the planning, whichever the view.
#[derive(Serialize)]
pub struct Block {
    /// `meeting:id`
    key: String,
    /// What dragging it writes, for who may.
    moves: Option<Moves>,
    /// The minutes of the day it takes up, where hours are drawn.
    span: Option<(i64, i64)>,
    href: String,
    /// The class that colors it.
    tone: String,
    icon: &'static str,
    title: String,
    detail: String,
    /// What it says when it is pointed at.
    hint: String,
    /// The member's answer to a meeting.
    mark: Option<String>,
    is_request: bool,
    /// Where it is drawn, for `data-style`.
    style: String,
}

/// How `drag.js` moves a block.
#[derive(Serialize)]
struct Moves {
    kind: &'static str,
    /// Where its new hours go.
    sends: String,
    /// `2026-12-21T18:30`, on the server's clock.
    start: String,
    minutes: i64,
    /// Whether it has a length to change.
    resizes: bool,
    /// Dropped beside the planning: a task goes `back` to those with no day, a
    /// call is `delete`d, a meeting has a dialog to `ask` what goes with it.
    removal: &'static str,
    /// Where that is written, but for the meeting.
    removes: String,
    /// What is said while it can be undone.
    removed: String,
}

/// A day of the week above the phones' views.
#[derive(Serialize)]
pub struct StripDay {
    weekday: String,
    number: u32,
    label: String,
    href: String,
    is_today: bool,
    is_shown: bool,
    has_items: bool,
}

#[derive(Serialize)]
pub struct Week {
    columns: String,
    days: Vec<Day>,
    band: Vec<Block>,
    hours: Vec<Hour>,
}

#[derive(Serialize)]
struct Day {
    /// `2026-12-21`, for the script.
    key: String,
    weekday: String,
    number: String,
    label: String,
    is_today: bool,
    add: String,
    team: String,
    blocks: Vec<Block>,
    /// Where the present time is.
    now: Option<String>,
}

#[derive(Serialize)]
struct Hour {
    label: String,
    style: String,
}

#[derive(Serialize)]
pub struct Team {
    /// `2026-12-21`, and the minutes its lines go from and to, for the script.
    day: String,
    from: i64,
    to: i64,
    days: Vec<PageTab>,
    hours: Vec<Hour>,
    rows: Vec<Row>,
    now: Option<String>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    face: Face,
    /// `Libre`, `2 éléments · dès 18:00`
    state: String,
    grade: String,
    add: String,
    add_label: String,
    lanes: String,
    blocks: Vec<Block>,
}

#[derive(Serialize)]
pub struct Face {
    pub name: String,
    pub avatar: Option<String>,
}

#[derive(Serialize)]
pub struct List {
    filters: Vec<PageTab>,
    days: Vec<ListDay>,
}

#[derive(Serialize)]
struct ListDay {
    label: String,
    is_today: bool,
    add: String,
    add_label: String,
    requests: Vec<Request>,
    lines: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    block: Block,
    faces: Vec<Face>,
    answer: Option<Answer>,
}

/// The member's answer to a meeting they may still come to.
#[derive(Serialize)]
pub struct Answer {
    /// `/PRESENT` or `/ABSENT` comes after it; alone, it takes a reason.
    pub sends: String,
    pub is_present: bool,
    pub is_absent: bool,
}

/// An absence to decide.
#[derive(Serialize)]
pub struct Request {
    face: Face,
    when: String,
    question: String,
    /// `/APPROVED` or `/REJECTED` comes after it.
    sends: String,
    /// To where it is on the planning.
    see: String,
    see_label: String,
    approve_label: String,
    refuse_label: String,
}

#[derive(Serialize)]
pub struct Month {
    weekdays: Vec<String>,
    days: Vec<MonthDay>,
}

#[derive(Serialize)]
struct MonthDay {
    key: String,
    number: u32,
    label: String,
    href: String,
    is_today: bool,
    /// Of the month before or after.
    is_out: bool,
    blocks: Vec<Block>,
    more: Option<String>,
}

impl Face {
    pub fn of(person: Option<&Person>) -> Self {
        Self {
            name: super::answer::name_of(person),
            avatar: person.and_then(|person| person.avatar_url.clone()),
        }
    }
}

impl Answer {
    /// `None` when it is too late, or for who isn't in the staff.
    pub fn to(meeting: &Meeting, me: Option<&str>, address: &Address) -> Option<Self> {
        let is_open = matches!(meeting.status.as_str(), "SCHEDULED" | "IN_PROGRESS");
        let me = me.filter(|_| is_open)?;
        let given = meeting
            .presences
            .iter()
            .find(|presence| presence.staff_user_id == me)
            .map(|presence| presence.status == "PRESENT");
        Some(Self {
            sends: address.to(&format!("/meetings/{}/answer", meeting.id)),
            is_present: given == Some(true),
            is_absent: given == Some(false),
        })
    }

    pub fn is_given(&self) -> bool {
        self.is_present || self.is_absent
    }

    fn mark(&self) -> Option<String> {
        let name = if self.is_present {
            "planning_rsvp_present"
        } else {
            "planning_rsvp_absent"
        };
        self.is_given().then(|| text(name))
    }
}

/// The days `view` shows, and what the bot is asked for.
pub fn days_shown(view: View, day: NaiveDate) -> Vec<NaiveDate> {
    let (first, count) = match view {
        View::Week | View::Day | View::Team | View::List => (monday_of(day), DAYS_PER_WEEK),
        View::Month => {
            let start = day.with_day(1).unwrap_or(day);
            let first = monday_of(start);
            let after = start
                .checked_add_months(chrono::Months::new(1))
                .unwrap_or(start);
            let weeks = ((after - first).num_days() + DAYS_PER_WEEK - 1) / DAYS_PER_WEEK;
            (first, weeks * DAYS_PER_WEEK)
        }
    };
    (0..count)
        .map(|index| first + TimeDelta::days(index))
        .collect()
}

/// `21 déc.`, or `21 déc. – 23 déc.`
pub fn period(first: NaiveDate, last: Option<NaiveDate>) -> String {
    match last {
        Some(last) if last == first => short_day(first),
        Some(last) => format!("{} – {}", short_day(first), short_day(last)),
        None => format!("{} →", short_day(first)),
    }
}

fn percent(part: i64, whole: i64) -> f64 {
    part as f64 * 100.0 / whole as f64
}

fn hour_label(hour: i64) -> String {
    format!("{hour:02}:00")
}

/// Side by side what is at the same time: for each span, sorted by start, its
/// lane and how many there are where it is.
fn lanes(spans: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut placed: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    let mut ends: Vec<i64> = Vec::new();
    let mut group = 0;
    for (index, (start, end)) in spans.iter().enumerate() {
        if ends.iter().all(|busy_until| busy_until <= start) {
            share(&mut placed[group..], ends.len());
            group = index;
            ends.clear();
        }
        let free = ends.iter().position(|busy_until| busy_until <= start);
        let lane = free.unwrap_or(ends.len());
        if lane == ends.len() {
            ends.push(*end);
        } else {
            ends[lane] = *end;
        }
        placed.push((lane, 1));
    }
    share(&mut placed[group..], ends.len());
    placed
}

fn share(group: &mut [(usize, usize)], count: usize) {
    for (_, lanes) in group {
        *lanes = count;
    }
}

impl<'a> Scene<'a> {
    fn requests_shown(&self) -> impl Iterator<Item = &'a Item<'a>> {
        let shows = self.shows_requests;
        self.requests.iter().filter(move |_| shows)
    }

    /// What is on `day`, then what is left to decide on it, by start.
    fn on(&self, day: NaiveDate) -> Vec<(&Item<'a>, bool)> {
        let mut found: Vec<_> = self
            .items
            .iter()
            .map(|item| (item, false))
            .chain(self.requests_shown().map(|item| (item, true)))
            .filter(|(item, _)| item.covers(day, &self.clock))
            .collect();
        found.sort_by_key(|(item, _)| (item.start, item.end));
        found
    }

    fn color(&self, item: &Item) -> String {
        let index = item
            .owner()
            .filter(|_| self.by_person)
            .and_then(|owner| self.staff.iter().position(|person| person.id == owner));
        match index {
            Some(index) => person_color(index),
            None => format!("layer--{}", item.layer.about().key),
        }
    }

    fn answer(&self, item: &Item) -> Option<Answer> {
        match &item.source {
            Source::Meeting(meeting) => Answer::to(meeting, self.me, self.address),
            _ => None,
        }
    }

    /// The meetings for who manages them, a call for its creator, a task for its
    /// creator and for who has it.
    fn moves(&self, item: &Item) -> Option<Moves> {
        let is_mine = |id: Option<&str>| id.is_some() && id == self.me;
        let to = |path: &str| self.address.to(path);
        let (may, path, removal, removed) = match &item.source {
            Source::Meeting(meeting) => (
                self.rights.manages_meetings && meeting.status == "SCHEDULED",
                format!("/meetings/{}", meeting.id),
                "ask",
                "",
            ),
            Source::Call(call) => (
                self.rights.settings || is_mine(Some(&call.creator_id)),
                format!("/calls/{}", call.id),
                "delete",
                "planning_undo_removed",
            ),
            Source::Task(task) => (
                self.rights.settings
                    || is_mine(Some(&task.assignee_id))
                    || is_mine(task.creator_id.as_deref()),
                format!("/tasks/{}", task.id),
                "back",
                "planning_undo_task_back",
            ),
            _ => return None,
        };
        may.then(|| Moves {
            kind: item.layer.about().key,
            sends: to(&format!("{path}/move")),
            start: self.clock.field(&item.start),
            minutes: (item.end - item.start).num_minutes(),
            resizes: item.layer != Layer::Task,
            removes: to(&match removal {
                "back" => format!("{path}/undated"),
                _ => format!("{path}/delete"),
            }),
            removal,
            removed: if removed.is_empty() {
                String::new()
            } else {
                text_with(removed, &[("title", &item.title)])
            },
        })
    }

    fn block(&self, item: &Item, is_request: bool, style: String) -> Block {
        let clock = &self.clock;
        let about = item.layer.about();
        let title = match &item.who {
            Some(who) if is_request => text_with("pln_b_absent_q", &[("name", who)]),
            Some(who) if item.title.is_empty() => who.clone(),
            Some(who) => format!("{who} · {}", item.title),
            None => item.title.clone(),
        };
        let detail = if item.is_whole_day {
            text("cal_all_day")
        } else if item.layer.is_instant() {
            clock.time(&item.start)
        } else {
            format!("{} – {}", clock.time(&item.start), clock.time(&item.end))
        };
        let kind = if is_request {
            text("pln_b_absence_pending")
        } else {
            text(about.label)
        };
        Block {
            key: item.key(),
            moves: self.moves(item),
            span: None,
            href: self.address.opening(&item.key()),
            tone: self.color(item),
            icon: about.icon,
            hint: format!("{title}\n{kind} · {detail}"),
            mark: self.answer(item).and_then(|answer| answer.mark()),
            title,
            detail,
            is_request,
            style,
        }
    }

    /// The minutes `item` takes up in `day`.
    fn span(&self, item: &Item, day: NaiveDate) -> (i64, i64) {
        let clock = &self.clock;
        let start = if clock.date(&item.start) < day {
            0
        } else {
            clock.minutes(&item.start)
        };
        let end = if clock.date(&item.end) > day {
            MINUTES_PER_DAY
        } else {
            clock.minutes(&item.end)
        };
        let start = start.min(MINUTES_PER_DAY - SHORTEST_BLOCK);
        (start, end.max(start + SHORTEST_BLOCK))
    }

    /// The hour things added to `day` start at: the usual one, or the next one
    /// to come today.
    fn adding(&self, day: NaiveDate, kind: &str, person: &str) -> String {
        let usual = day.and_time(USUAL_START);
        let next = self.clock.now + TimeDelta::hours(1);
        let at = if day == self.clock.today() && self.clock.instant(usual) < next {
            let next = self.clock.field(&next);
            format!("{}00", next.trim_end_matches(|letter| letter != ':'))
        } else {
            usual.format("%Y-%m-%dT%H:%M").to_string()
        };
        self.address
            .with(&[("new", kind), ("at", &at), ("person", person)])
    }

    pub fn week(&self) -> Week {
        let mut days = days_shown(View::Week, self.address.day);
        if self.address.view == View::Day {
            days = vec![self.address.day];
        }
        let is_free = |day: &NaiveDate| self.on(*day).is_empty() && *day != self.clock.today();
        if !self.keeps_weekend
            && days.len() > 1
            && days.iter().filter(|day| is_weekend(**day)).all(is_free)
        {
            days.retain(|day| !is_weekend(*day));
        }
        Week {
            columns: format!("--days: {}", days.len()),
            band: self.band(&days),
            hours: (1..24)
                .map(|hour| Hour {
                    label: hour_label(hour),
                    style: format!("--at: {:.3}%", percent(hour, 24)),
                })
                .collect(),
            days: days.iter().map(|day| self.day(*day)).collect(),
        }
    }

    fn day(&self, day: NaiveDate) -> Day {
        let clock = &self.clock;
        let timed: Vec<_> = self
            .on(day)
            .into_iter()
            .filter(|(item, _)| !item.is_long())
            .map(|(item, is_request)| (item, is_request, self.span(item, day)))
            .collect();
        let is_today = day == clock.today();
        Day {
            key: day.to_string(),
            weekday: short_weekday(day),
            number: day.day().to_string(),
            label: long_day(day),
            is_today,
            add: self.adding(day, "meeting", ""),
            team: self
                .address
                .with(&[("view", "team"), ("date", &day.to_string())]),
            blocks: self.side_by_side(&timed, |(start, end), lane, count| {
                format!(
                    "--top: {:.3}%; --height: {:.3}%; --left: {:.3}%; --width: {:.3}%",
                    percent(start, MINUTES_PER_DAY),
                    percent(end - start, MINUTES_PER_DAY),
                    percent(lane as i64, count as i64),
                    percent(1, count as i64),
                )
            }),
            now: is_today.then(|| {
                let at = percent(clock.minutes(&clock.now), MINUTES_PER_DAY);
                format!("--at: {at:.3}%")
            }),
        }
    }

    /// The blocks of a day, each saying what it is at the same time as.
    fn side_by_side(
        &self,
        timed: &[(&Item<'a>, bool, (i64, i64))],
        place: impl Fn((i64, i64), usize, usize) -> String,
    ) -> Vec<Block> {
        let spans: Vec<_> = timed.iter().map(|(.., span)| *span).collect();
        timed
            .iter()
            .zip(lanes(&spans))
            .enumerate()
            .map(|(index, ((item, is_request, span), (lane, count)))| {
                let mut block = self.block(item, *is_request, place(*span, lane, count));
                block.span = Some(*span);
                // Its bar has no hour of its own.
                block.moves = block.moves.filter(|_| !item.is_long());
                let clashing: Vec<_> = timed
                    .iter()
                    .enumerate()
                    .filter(|(other, (.., (start, end)))| {
                        *other != index && *start < span.1 && *end > span.0
                    })
                    .map(|(_, (item, ..))| item.title.as_str())
                    .collect();
                if !clashing.is_empty() {
                    let clash = text_with("pln_b_clash", &[("titles", &clashing.join(", "))]);
                    block.hint = format!("{}\n{clash}", block.hint);
                }
                block
            })
            .collect()
    }

    /// What lasts a day or more, in bars above the hours.
    fn band(&self, days: &[NaiveDate]) -> Vec<Block> {
        let mut long: Vec<_> = self
            .items
            .iter()
            .map(|item| (item, false))
            .chain(self.requests_shown().map(|item| (item, true)))
            .filter(|(item, _)| item.is_long())
            .filter_map(|(item, is_request)| {
                let covered = |day: &NaiveDate| item.covers(*day, &self.clock);
                let first = days.iter().position(covered)?;
                let last = days.iter().rposition(covered)?;
                Some((first, last, item, is_request))
            })
            .collect();
        long.sort_by_key(|(first, last, ..)| (*first, std::cmp::Reverse(*last)));
        // The last day taken in each row.
        let mut rows: Vec<usize> = Vec::new();
        long.into_iter()
            .map(|(first, last, item, is_request)| {
                let free = rows.iter().position(|taken| *taken < first);
                let row = free.unwrap_or(rows.len());
                if row == rows.len() {
                    rows.push(last);
                } else {
                    rows[row] = last;
                }
                let style = format!(
                    "--from: {}; --span: {}; --row: {}",
                    first + 1,
                    last - first + 1,
                    row + 1
                );
                let block = self.block(item, is_request, style);
                Block {
                    moves: None,
                    ..block
                }
            })
            .collect()
    }

    pub fn team(&self) -> Team {
        let (day, clock) = (self.address.day, &self.clock);
        let shown = self.on(day);
        let timed = shown
            .iter()
            .filter(|(item, _)| !item.is_long() && !item.owners.is_empty())
            .map(|(item, _)| self.span(item, day));
        let (mut first, mut last) = TEAM_HOURS;
        for (start, end) in timed {
            first = first.min(start / MINUTES_PER_HOUR);
            last = last.max((end + MINUTES_PER_HOUR - 1) / MINUTES_PER_HOUR);
        }
        let (from, to) = (first * MINUTES_PER_HOUR, last * MINUTES_PER_HOUR);
        let at = |minutes: i64| percent(minutes.clamp(from, to) - from, to - from);
        let now = clock.minutes(&clock.now);
        Team {
            day: day.to_string(),
            from,
            to,
            days: days_shown(View::Team, day)
                .into_iter()
                .map(|other| PageTab {
                    label: format!("{} {}", short_weekday(other), other.day()),
                    icon: "",
                    href: self.address.at_day(other),
                    active: other == day,
                })
                .collect(),
            hours: (first..last)
                .map(|hour| Hour {
                    label: hour_label(hour),
                    style: format!("--at: {:.3}%", at(hour * MINUTES_PER_HOUR)),
                })
                .collect(),
            rows: self
                .people_shown()
                .map(|person| {
                    let own: Vec<_> = shown
                        .iter()
                        .filter(|(item, _)| item.owners.contains(&person.id.as_str()))
                        .map(|(item, is_request)| {
                            let span = if item.is_long() {
                                (from, to)
                            } else {
                                self.span(item, day)
                            };
                            (*item, *is_request, span)
                        })
                        .collect();
                    let spans: Vec<_> = own.iter().map(|(.., span)| *span).collect();
                    let most = lanes(&spans).into_iter().map(|(_, count)| count).max();
                    Row {
                        id: person.id.clone(),
                        state: self.state(&own),
                        face: Face::of(Some(person)),
                        grade: person.grade.clone().unwrap_or_default(),
                        add: self.adding(day, "task", &person.id),
                        add_label: text_with("pln_b_add_for", &[("name", &person.name())]),
                        lanes: format!("--lanes: {}", most.unwrap_or(1)),
                        blocks: self.side_by_side(&own, |(start, end), lane, _| {
                            format!(
                                "--left: {:.3}%; --width: {:.3}%; --lane: {lane}",
                                at(start),
                                at(end) - at(start),
                            )
                        }),
                    }
                })
                .collect(),
            now: (day == clock.today() && (from..to).contains(&now))
                .then(|| format!("--at: {:.3}%", at(now))),
        }
    }

    /// What someone's day comes down to.
    fn state(&self, own: &[(&Item<'a>, bool, (i64, i64))]) -> String {
        if own.iter().any(|(_, is_request, _)| *is_request) {
            return text("pln_b_absence_pending");
        }
        if own.iter().any(|(item, ..)| item.layer == Layer::Absence) {
            return text("pln_m_absent");
        }
        if own.is_empty() {
            return text("pln_m_free");
        }
        let Some((first, ..)) = own.iter().find(|(item, ..)| !item.is_long()) else {
            return text("cal_all_day");
        };
        let time = self.clock.time(&first.start);
        if own.len() == 1 {
            text_with("pln_m_items_one", &[("time", &time)])
        } else {
            let count = own.len().to_string();
            text_with("pln_m_items", &[("count", &count), ("time", &time)])
        }
    }

    pub fn strip(&self) -> Vec<StripDay> {
        days_shown(View::Week, self.address.day)
            .into_iter()
            .map(|day| StripDay {
                weekday: short_weekday(day),
                number: day.day(),
                label: long_day(day),
                href: self.address.at_day(day),
                is_today: day == self.clock.today(),
                is_shown: day == self.address.day,
                has_items: !self.on(day).is_empty(),
            })
            .collect()
    }

    /// The people picked, or the whole staff when it is only one.
    fn people_shown(&self) -> impl Iterator<Item = &'a Person> {
        let picks = self.chosen.len() > 1;
        self.staff
            .iter()
            .copied()
            .filter(move |person| !picks || self.chosen.contains(&person.id))
    }

    pub fn list(&self) -> List {
        let filter = |label: &str, only: &str, active: bool| PageTab {
            label: text(label),
            icon: "",
            href: self.address.with(&[("only", only)]),
            active,
        };
        let keeps = |layer: Layer| self.only.is_none_or(|only| only == layer);
        let kinds = LIST_LAYERS
            .iter()
            .map(|(layer, label)| filter(label, layer.about().key, self.only == Some(*layer)));
        List {
            filters: std::iter::once(filter("pln_c_filter_all", "", self.only.is_none()))
                .chain(kinds)
                .collect(),
            days: days_shown(View::List, self.address.day)
                .into_iter()
                .map(|day| {
                    let label = long_day(day);
                    let shown = self.on(day);
                    let of = |is_request: bool| {
                        shown.iter().filter(move |(item, request)| {
                            *request == is_request && keeps(item.layer)
                        })
                    };
                    ListDay {
                        is_today: day == self.clock.today(),
                        add: self.adding(day, "meeting", ""),
                        add_label: text_with("pln_c_day_add", &[("day", &label)]),
                        label,
                        requests: of(true)
                            .filter_map(|(item, _)| self.request(item))
                            .collect(),
                        lines: of(false)
                            .map(|(item, _)| Line {
                                block: self.block(item, false, String::new()),
                                faces: self.faces(item),
                                answer: self.answer(item),
                            })
                            .collect(),
                    }
                })
                .collect(),
        }
    }

    /// Those an item is about; a meeting is everyone's.
    fn faces(&self, item: &Item) -> Vec<Face> {
        if matches!(item.source, Source::Meeting(_)) {
            return Vec::new();
        }
        self.staff
            .iter()
            .filter(|person| item.owners.contains(&person.id.as_str()))
            .map(|person| Face::of(Some(person)))
            .collect()
    }

    pub fn request(&self, item: &Item) -> Option<Request> {
        let Source::Absence(absence) = &item.source else {
            return None;
        };
        let face = Face::of(absence.staff_member.as_ref());
        let first = self.clock.date(&absence.start_date);
        let last = absence.end_date.as_ref().map(|end| self.clock.date(end));
        let when = period(first, last);
        let name = face.name.clone();
        let named = |text: &str| text_with(text, &[("name", &name)]);
        // The other views don't draw it, or not as something to decide.
        let view = match self.address.view {
            View::Team => "team",
            View::Day => "day",
            _ => "week",
        };
        Some(Request {
            sends: self.address.to(&format!("/absences/{}/status", absence.id)),
            see: self
                .address
                .with(&[("view", view), ("date", &first.to_string())]),
            see_label: text_with("pln_c_see_request", &[("name", &name), ("when", &when)]),
            question: named("pln_c_pending_name"),
            approve_label: named("pln_c_approve"),
            refuse_label: named("pln_c_refuse"),
            when: text_with("pln_c_pending_when", &[("when", &when)]),
            face,
        })
    }

    pub fn month(&self) -> Month {
        let month = self.address.day.month();
        let days = days_shown(View::Month, self.address.day);
        Month {
            weekdays: days
                .iter()
                .take(DAYS_PER_WEEK as usize)
                .map(|day| short_weekday(*day))
                .collect(),
            days: days
                .into_iter()
                .map(|day| {
                    let shown = self.on(day);
                    let left = shown.len().saturating_sub(MOST_IN_MONTH);
                    MonthDay {
                        key: day.to_string(),
                        number: day.day(),
                        label: long_day(day),
                        href: self
                            .address
                            .with(&[("view", "week"), ("date", &day.to_string())]),
                        is_today: day == self.clock.today(),
                        is_out: day.month() != month,
                        blocks: shown
                            .iter()
                            .take(MOST_IN_MONTH)
                            .map(|(item, is_request)| self.block(item, *is_request, String::new()))
                            .collect(),
                        more: (left > 0)
                            .then(|| text_with("cal_more", &[("n", &left.to_string())])),
                    }
                })
                .collect(),
        }
    }
}

/// The class of the color of the staff's `index`th member.
pub fn person_color(index: usize) -> String {
    format!("person--{}", index % PERSON_COLORS + 1)
}
