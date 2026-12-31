//! Whether a ticket may be brought back: how many times, how soon, and for a member with how
//! many others.
// Bot: ticketLifecycleService.ts, `checkRestoreEligibility`.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang};

use super::{
    super::{
        panel_types::{PanelType, Room},
        quotas::{self, OverQuota, most_restored},
    },
    own,
};
use crate::setup::settings::TicketSettings;
use base_database::db::now;
use entities_support::ticket::{Model, TicketStatus};

/// Why the ticket may not be restored now, `None` when it may: the second time waits
/// a day, the third a week.
pub fn refusal(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<String> {
    let why = |key: &str, name: &str, value: i64| {
        let value = value.to_string();
        own(lang, &format!("restore_{key}"), &[(name, &value)])
    };
    if !matches!(ticket.status, TicketStatus::Closed | TicketStatus::Archived) {
        return Some(why("closed_only", "", 0));
    }
    if ticket.transcript_id.is_none() {
        return Some(why("no_transcript", "", 0));
    }
    let count = ticket.restore_count;
    if let Some(most) = most(ticket, settings, lang).filter(|most| count >= *most) {
        return Some(why("limit", "max", i64::from(most)));
    }

    let left = (next_time(ticket)? - now()).num_milliseconds();
    let (key, name, unit) = if count == 1 {
        ("wait_day", "hours", 3_600_000)
    } else {
        ("wait_week", "days", 86_400_000)
    };
    (left > 0).then(|| why(key, name, (left + unit - 1) / unit))
}

/// When the ticket may be restored again, `None` when nothing makes it wait.
// Bot: ticketLifecycleService.ts, `nextRestoreAvailableAt`.
pub fn next_time(ticket: &Model) -> Option<NaiveDateTime> {
    let wait = match ticket.restore_count {
        1 => TimeDelta::days(1),
        2 => TimeDelta::days(7),
        _ => return None,
    };
    Some(ticket.last_restored_at? + wait)
}

/// What keeps the member from one more ticket, by the limits of the type of this one: a
/// ticket brought back takes a place as a new one does.
// Bot: ticketService.ts, `handleTicketHistoryAction`, which only read those of the server.
pub async fn over_quota(
    db: &ADb,
    ticket: &Model,
    settings: &TicketSettings,
    lang: &Lang,
) -> Result<Option<OverQuota>, DbErr> {
    let kind = type_of(ticket, settings, lang).unwrap_or_else(|| {
        // Gone since: only the limits of the server are left.
        let room = Room {
            label: String::new(),
            category_id: None,
            is_on_staff_server: false,
            staff_server_category_id: None,
        };
        PanelType::of_module("", room)
    });
    quotas::over_quota(db, &ticket.guild_id, &ticket.user_id, settings, &kind).await
}

fn type_of(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<PanelType> {
    let mut types = PanelType::all(settings, lang).into_iter();
    let type_id = ticket.ticket_type_id.as_deref();
    types.find(|kind| Some(kind.id.as_str()) == type_id)
}

/// The times a ticket of its type may be restored, `None` without any limit.
pub fn most(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<i32> {
    most_restored(settings, type_of(ticket, settings, lang).as_ref())
}
