//! The team over a day.
use runique::chrono::Datelike;
use runique::prelude::*;

use super::{
    MINUTES_PER_HOUR, Scene,
    blocks::Block,
    days_shown,
    list::Face,
    percent,
    week::{Hour, hour_label, lanes},
};
use crate::{
    address::View,
    clock::short_weekday,
    items::{Item, Layer},
};
use tools::{
    figures::measures::PageTab,
    writing::translated_texts::{text, text_with},
};

/// The hours the team's day shows, unless something is out of them.
const TEAM_HOURS: (i64, i64) = (8, 23);

#[derive(Serialize)]
pub struct Team<'a> {
    /// `2026-12-21`, and the minutes its lines go from and to, for the script.
    pub(super) day: String,
    from: i64,
    to: i64,
    days: Vec<PageTab>,
    hours: Vec<Hour>,
    rows: Vec<Row<'a>>,
    pub(super) now: Option<String>,
}

#[derive(Serialize)]
struct Row<'a> {
    id: &'a str,
    face: Face<'a>,
    /// `Libre`, `2 éléments · dès 18:00`
    state: String,
    grade: &'a str,
    add: String,
    add_label: String,
    lanes: String,
    blocks: Vec<Block<'a>>,
}

impl<'a> Scene<'a> {
    pub fn team(&self) -> Team<'a> {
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
                        id: &person.id,
                        state: self.state(&own),
                        face: Face::of(Some(person)),
                        grade: person.grade.as_deref().unwrap_or_default(),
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
}
