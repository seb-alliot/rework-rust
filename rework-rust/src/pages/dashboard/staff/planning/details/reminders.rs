//! The reminders about an item.
use runique::prelude::*;

use super::Reader;
use crate::{answer::Reminder, clock::long_day};
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct Reminders<'a> {
    pub(super) title: String,
    lines: Vec<ReminderLine<'a>>,
    sends: String,
    /// What the reminder is about: the name of its field and its id.
    about: (&'static str, &'a str),
    /// The channel of a call, to be reminded there.
    channel: Option<&'a str>,
}

#[derive(Serialize)]
struct ReminderLine<'a> {
    message: &'a str,
    when: String,
    sends: String,
}

impl<'a> Reader<'a> {
    pub(super) fn reminders(
        &self,
        reminders: &'a [Reminder],
        about: &'static str,
        id: &'a str,
        channel: Option<&'a str>,
    ) -> Reminders<'a> {
        let mut sorted: Vec<_> = reminders.iter().collect();
        sorted.sort_by_key(|reminder| reminder.target_time);
        Reminders {
            title: text_with(
                "planning_reminders_title",
                &[("count", &reminders.len().to_string())],
            ),
            lines: sorted
                .into_iter()
                .map(|reminder| {
                    let clock = &self.clock;
                    let date = format!(
                        "{} {}",
                        long_day(clock.date(&reminder.target_time)),
                        clock.time(&reminder.target_time)
                    );
                    let sent = text(if reminder.fired {
                        "planning_reminder_sent"
                    } else {
                        "planning_reminder_scheduled"
                    });
                    let at = text_with("planning_reminder_at", &[("date", &date)]);
                    ReminderLine {
                        message: &reminder.message,
                        when: format!("{at} {sent}"),
                        sends: self
                            .address
                            .to(&format!("/reminders/{}/delete", reminder.id)),
                    }
                })
                .collect(),
            sends: self.address.to("/reminders"),
            about: (about, id),
            channel,
        }
    }
}
