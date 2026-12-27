//! The planning as a list, and the absences to answer.
use std::borrow::Cow;

use runique::prelude::*;

use super::{Scene, blocks::Block, days_shown, period};
use crate::{
    address::{Address, View},
    answer::{Meeting, Person},
    clock::long_day,
    items::{Item, Layer, Source},
};
use tools::{
    figures::measures::PageTab,
    writing::translated_texts::{text, text_with},
};

/// The layers the list may keep alone.
const LIST_LAYERS: [(Layer, &str); 4] = [
    (Layer::Meeting, "pl_tab_meetings"),
    (Layer::Absence, "pl_tab_absences"),
    (Layer::Call, "pl_tab_calls"),
    (Layer::Task, "pl_tab_tasks"),
];

#[derive(Serialize)]
pub struct Face<'a> {
    pub name: Cow<'a, str>,
    pub avatar: Option<&'a str>,
}

#[derive(Serialize)]
pub struct List<'a> {
    filters: Vec<PageTab>,
    days: Vec<ListDay<'a>>,
}

#[derive(Serialize)]
struct ListDay<'a> {
    label: String,
    is_today: bool,
    add: String,
    add_label: String,
    requests: Vec<Request<'a>>,
    lines: Vec<Line<'a>>,
}

#[derive(Serialize)]
struct Line<'a> {
    block: Block<'a>,
    faces: Vec<Face<'a>>,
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
pub struct Request<'a> {
    face: Face<'a>,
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

impl<'a> Face<'a> {
    pub fn of(person: Option<&'a Person>) -> Self {
        Self {
            name: crate::answer::name_of(person),
            avatar: person.and_then(|person| person.avatar_url.as_deref()),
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

    pub(super) fn mark(&self) -> Option<String> {
        let name = if self.is_present {
            "planning_rsvp_present"
        } else {
            "planning_rsvp_absent"
        };
        self.is_given().then(|| text(name))
    }
}

impl<'a> Scene<'a> {
    pub(super) fn requests_shown(&self) -> impl Iterator<Item = &Item<'a>> {
        let shows = self.shows_requests;
        self.requests.iter().filter(move |_| shows)
    }

    pub(super) fn answer(&self, item: &Item) -> Option<Answer> {
        match &item.source {
            Source::Meeting(meeting) => Answer::to(meeting, self.me, self.address),
            _ => None,
        }
    }

    pub fn list(&self) -> List<'a> {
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
    fn faces(&self, item: &Item<'a>) -> Vec<Face<'a>> {
        if matches!(item.source, Source::Meeting(_)) {
            return Vec::new();
        }
        self.staff
            .iter()
            .filter(|person| item.owners.contains(&person.id.as_str()))
            .map(|person| Face::of(Some(person)))
            .collect()
    }

    pub fn request(&self, item: &Item<'a>) -> Option<Request<'a>> {
        let Source::Absence(absence) = &item.source else {
            return None;
        };
        let face = Face::of(absence.staff_member.as_ref());
        let first = self.clock.date(&absence.start_date);
        let last = absence.end_date.as_ref().map(|end| self.clock.date(end));
        let when = period(first, last);
        let name = &face.name;
        let named = |text: &str| text_with(text, &[("name", name)]);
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
            see_label: text_with("pln_c_see_request", &[("name", name), ("when", &when)]),
            question: named("pln_c_pending_name"),
            approve_label: named("pln_c_approve"),
            refuse_label: named("pln_c_refuse"),
            when: text_with("pln_c_pending_when", &[("when", &when)]),
            face,
        })
    }
}
