//! What is opened over the planning: an item, or a meeting to change.

use super::Planning;
use crate::{
    answer::{Calendar, Extras},
    details::{self, Details},
    forms::Edited,
    items::{self, Item, Layer},
};

impl<'a> Planning<'a> {
    pub(super) fn open(&self) -> Option<Details<'a>> {
        let key = self.asked.open.as_deref()?;
        let (layer, id) = key.split_once(':')?;
        let layer = Layer::named(layer)?;
        let mut details = self.read(layer, id)?;
        details.sheet = matches!(
            layer,
            Layer::Meeting | Layer::Call | Layer::Absence | Layer::Task
        )
        .then(|| self.address.opening(key));
        Some(details)
    }

    fn read(&self, layer: Layer, id: &str) -> Option<Details<'a>> {
        let answers = self.answers;
        let reader = details::Reader {
            clock: self.clock,
            rights: self.rights,
            me: self.me.map(|me| me.id.as_str()),
            staff: self.staff,
            step: self.asked.step(),
            channels: &answers.channels,
            sees_members: self.rights.settings || self.state.may_view("members"),
            lists: answers.lists.as_ref(),
            guild_id: self.guild_id,
            address: self.address,
        };
        // A task with no day isn't on the planning.
        let mut tasks = answers
            .calendar
            .tasks
            .iter()
            .chain(&answers.tasks)
            .chain(&answers.around.tasks);
        if let Some(task) = tasks.find(|task| layer == Layer::Task && task.id == id) {
            let at = task.due_date.unwrap_or(self.clock.now);
            return Some(reader.read(&Item::of_task(task, at)));
        }
        if !self.may_see(layer) {
            return None;
        }
        let read = |calendar: &'a Calendar, extras: &'a Extras| {
            items::all_items(calendar, extras, self.staff, self.days, &self.clock)
                .find(|item| item.layer == layer && item.id == id)
                .map(|item| reader.read(&item))
        };
        read(&answers.calendar, &answers.extras)
            .or_else(|| read(&answers.around, &answers.today_extras))
    }

    pub(super) fn edited(&self) -> Option<Edited<'a>> {
        let id = self.asked.edit.as_deref()?;
        let meetings = self.answers.calendar.meetings.iter();
        let meeting = meetings
            .chain(&self.answers.around.meetings)
            .find(|meeting| self.rights.manages_meetings && meeting.id == id)?;
        Some(Edited::of(
            meeting,
            self.address,
            self.guild_id,
            &self.clock,
        ))
    }
}
