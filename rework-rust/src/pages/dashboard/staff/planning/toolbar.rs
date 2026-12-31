//! The bar above the week: the period, what is shown and whose.
use std::{borrow::Cow, collections::HashSet};

use runique::{
    chrono::{Datelike, Months, TimeDelta},
    prelude::*,
};

use super::{EVERYONE, REQUESTS, content::Planning};
use crate::{
    address::{Asked, View},
    clock::{length, long_day, month_and_year, short_day},
    details::DEEDS,
    items::{Item, Layer, coverage_threshold},
    views::{Week, person_color},
};
use base_writing::sent_values::Filled;
use tools::{
    figures::measures::PageTab,
    forms::menu_items::MenuItem,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Toolbar<'a> {
    period: String,
    /// What the field that jumps to a day holds.
    pub(super) day: String,
    day_fields: Vec<(&'static str, &'a str)>,
    previous: String,
    next: String,
    /// `None` when today is shown.
    today: Option<String>,
    views: Vec<PageTab>,
    phone_views: Vec<PageTab>,
    search: &'a str,
    search_fields: Vec<(&'static str, &'a str)>,
    pub(super) new: String,
    pub(super) share: String,
    polls: String,
    availability: String,
    pub(super) settings: Vec<MenuItem>,
}

/// The layers and the people, to show or to hide.
#[derive(Serialize)]
pub(super) struct Display<'a> {
    fields: Vec<(&'static str, &'a str)>,
    pub(super) requests: LayerPick,
    pub(super) staff: Vec<LayerPick>,
    server: Vec<LayerPick>,
    grades: Vec<GradePick<'a>>,
    /// For who is in the staff.
    only_me: Option<String>,
    everyone: String,
}

#[derive(Serialize)]
pub(super) struct LayerPick {
    pub(super) key: &'static str,
    pub(super) label: String,
    pub(super) count: usize,
    is_shown: bool,
    pub(super) hint: String,
}

#[derive(Serialize)]
struct GradePick<'a> {
    name: Cow<'a, str>,
    people: Vec<PersonPick<'a>>,
}

#[derive(Serialize)]
struct PersonPick<'a> {
    id: &'a str,
    name: Cow<'a, str>,
    avatar: Option<&'a str>,
    color: String,
    is_shown: bool,
}

#[derive(Serialize)]
pub(super) struct Share<'a> {
    pub(super) period: String,
    pub(super) preview: Week<'a>,
    pub(super) is_empty: bool,
    /// Where another calendar reads the member's; only for the staff.
    pub(super) link: Option<&'a str>,
    pub(super) recap: String,
    /// Where the absences and the notes are read.
    pub(super) exports: String,
}

impl<'a> Planning<'a> {
    pub(super) fn period(&self) -> String {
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

    pub(super) fn toolbar(&self) -> Toolbar<'a> {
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
            search: self.asked.words(),
            search_fields: address.fields_without(&["q"]),
            new: address.with(&[("new", self.asked.first_kind())]),
            share: address.with(&[("share", "1")]),
            polls: address.with(&[("polls", "1")]),
            availability: address.with(&[("availability", "1")]),
            settings: self.settings(),
        }
    }

    pub(super) fn settings(&self) -> Vec<MenuItem> {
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
            MenuItem {
                label: text_with(
                    "planning_shift_step_menu",
                    &[("step", &length(self.asked.step()))],
                ),
                icon: "clock",
                href: address.with(&[("step", &self.asked.next_step().to_string())]),
                ..MenuItem::default()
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
            let (label, approval) = if self.answers.requires_approval {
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

    pub(super) fn display(
        &self,
        every: &[Item],
        hidden: &HashSet<&str>,
        requests: usize,
    ) -> Display<'a> {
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
    fn grade_picks(&self) -> Vec<GradePick<'a>> {
        let by_person = Asked::is(&self.asked.colors, "person");
        let mut picks: Vec<(i64, GradePick<'a>)> = Vec::new();
        for (index, person) in self.staff.iter().enumerate() {
            let pick = PersonPick {
                id: &person.id,
                name: person.name(),
                avatar: person.avatar_url.as_deref(),
                color: if by_person {
                    person_color(index)
                } else {
                    String::new()
                },
                is_shown: self.chosen.contains(&person.id.as_str()),
            };
            let grade = person.grade.filled();
            let name = grade.map_or_else(|| text("planning_no_grade").into(), Cow::Borrowed);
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
