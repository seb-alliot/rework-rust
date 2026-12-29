//! An item drawn at its hour, and the moves it takes.
use std::borrow::Cow;

use runique::chrono::{NaiveDate, TimeDelta};
use runique::prelude::*;

use super::{
    Scene,
    week::{SHORTEST_BLOCK, USUAL_START},
};
use crate::{
    clock::MINUTES_PER_DAY,
    items::{Item, Layer, Source},
};
use tools::writing::translated_texts::{text, text_with};

/// Something on the planning, whichever the view.
#[derive(Serialize)]
pub struct Block<'a> {
    /// `meeting:id`
    pub(super) key: String,
    /// What dragging it writes, for who may.
    pub(super) moves: Option<Moves>,
    /// The minutes of the day it takes up, where hours are drawn.
    pub(super) span: Option<(i64, i64)>,
    pub(super) href: String,
    /// The class that colors it.
    pub(super) tone: String,
    pub(super) icon: &'static str,
    pub(super) title: Cow<'a, str>,
    pub(super) detail: String,
    /// What it says when it is pointed at.
    pub(super) hint: String,
    /// The member's answer to a meeting.
    pub(super) mark: Option<String>,
    pub(super) is_request: bool,
    /// Where it is drawn, for `data-style`.
    pub(super) style: String,
}

/// How `drag.js` moves a block.
#[derive(Serialize)]
pub(super) struct Moves {
    kind: &'static str,
    /// Where its new hours go.
    sends: String,
    /// `2026-12-21T18:30`, on the server's clock.
    pub(super) start: String,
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

impl<'a> Scene<'a> {
    /// The meetings for who manages them, a call for its creator, a task for its
    /// creator and for who has it.
    pub(super) fn moves(&self, item: &Item) -> Option<Moves> {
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

    pub(super) fn block(&self, item: &Item<'a>, is_request: bool, style: String) -> Block<'a> {
        let clock = &self.clock;
        let about = item.layer.about();
        let title = match &item.who {
            Some(who) if is_request => text_with("pln_b_absent_q", &[("name", who)]).into(),
            Some(who) if item.title.is_empty() => who.clone(),
            Some(who) => format!("{who} · {}", item.title).into(),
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
        let key = item.key();
        Block {
            moves: self.moves(item),
            span: None,
            href: self.address.opening(&key),
            key,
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
    pub(super) fn span(&self, item: &Item, day: NaiveDate) -> (i64, i64) {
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
    pub(super) fn adding(&self, day: NaiveDate, kind: &str, person: &str) -> String {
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
}
