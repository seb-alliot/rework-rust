//! What the captcha shows both on the anti-raid and on the rules of the server.
use runique::{
    chrono::{NaiveDate, TimeDelta},
    translation::current_lang,
};

use super::{Chip, Label, Row, visibility::shown_over};
use tools::writing::{clock::short_weekday, translated_texts::text};

const TIMEOUT: &str = "captchaTimeoutMinutes";

/// Left waiting longer than this, a newcomer has the time to write to the members.
const SHORT_WAIT: i64 = 15;

/// `lun.`, or `Mon`: French writes its days without a capital.
fn day_name(day: NaiveDate) -> String {
    let name = short_weekday(day);
    if current_lang().code() == "fr" {
        name.to_lowercase()
    } else {
        name
    }
}

/// The days those who didn't pass the captcha are reminded, Monday first. The bot
/// counts them from Sunday.
pub fn captcha_reminder_days(ticked: &[i64]) -> Row {
    let monday = NaiveDate::default() + TimeDelta::days(4);
    let days = (0..7).map(|after_monday| {
        let day = (after_monday + 1) % 7;
        Chip {
            id: day.to_string(),
            name: day_name(monday + TimeDelta::days(after_monday)),
            is_on: ticked.contains(&day),
        }
    });
    Row::Chips {
        name: "captchaReminderDays",
        labels: vec![Label {
            text: text("cap_reminder_title"),
            when: None,
        }],
        chips: days.collect(),
        help: text("cap_reminder_help"),
        warning: None,
        when: None,
    }
}

/// Shown while the captcha leaves more than a short wait, for a server whose
/// private messages are open.
pub fn open_messages_warning(timeout: i64) -> Row {
    let mut when = shown_over(TIMEOUT, SHORT_WAIT);
    if let Some(when) = &mut when {
        when.follow(&timeout.to_string());
    }
    Row::Callout {
        text: text("cap_dm_hint"),
        level: "warning",
        when,
    }
}
