//! The blocks of the home page about the staff and what they do: absences and
//! meetings, the last changes, the notifications left to read, the staff's own
//! server.
use runique::chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::prelude::*;

use crate::{
    cards::{
        About, Card, CardLink, Empty, Line, Part, Said, Stat, first_lines, line_count, short_number,
    },
    layout::Item,
};
use base_writing::journal_texts::translated;
use dashboard_frame::layout::page_frame::AuditEntry;
use entities_settings::notification;
use tools::writing::clock::{Clock, long_day};
use tools::{
    page::page_links::link_to,
    writing::{
        local_dates::{DatedText, LocalDate},
        translated_texts::{counted, text, text_with},
    },
};

/// The name the bot signs its own changes with.
const BY_ITSELF: &str = "Automatique";
/// The lines of a list in a block of one row.
const USUAL_LINES: usize = 5;

/// `/absences`, as the bot answers it.
#[derive(Deserialize)]
pub struct Absences {
    absences: Vec<Absence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Absence {
    status: String,
    staff_display_name: Option<String>,
    reason: Option<String>,
}

/// `/meetings`, as the bot answers it.
#[derive(Deserialize)]
pub struct Meetings {
    meetings: Vec<Meeting>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meeting {
    title: String,
    scheduled_at: DateTime<Utc>,
}

/// The absences to settle and the meetings to come.
pub fn staff(
    absences: Option<Absences>,
    meetings: Option<Meetings>,
    item: &Item,
    guild_id: &str,
    zone: &Tz,
) -> Card {
    let clock = Clock {
        zone: *zone,
        now: Utc::now(),
    };
    let shown = if item.row_span >= 2 { 3 } else { 1 };
    let planning = || Some(link_to(guild_id, "/planning"));
    let mut waiting = absences.map_or_else(Vec::new, |answer| answer.absences);
    waiting.retain(|absence| matches!(absence.status.as_str(), "PENDING" | "ACKNOWLEDGED"));
    let mut coming = meetings.map_or_else(Vec::new, |answer| answer.meetings);
    coming.retain(|meeting| meeting.scheduled_at > clock.now);
    coming.sort_by_key(|meeting| meeting.scheduled_at);

    let filled = |said: Option<String>| said.filter(|said| !said.is_empty());
    let absences_title = if waiting.is_empty() {
        text("home_absences_none")
    } else {
        counted(
            waiting.len() as i64,
            "home_absences_one",
            "home_absences_count",
        )
    };
    let meetings_title = text(if coming.is_empty() {
        "home_meetings_none"
    } else {
        "home_next_meeting"
    });
    let absences = waiting.into_iter().map(|absence| Line {
        href: planning(),
        title: filled(absence.staff_display_name).unwrap_or_else(|| text("home_staff_member")),
        detail: filled(absence.reason),
        ..Line::default()
    });
    let meetings = coming.into_iter().map(|meeting| {
        let (at, day) = (&meeting.scheduled_at, clock.date(&meeting.scheduled_at));
        Line {
            href: planning(),
            date: Some(DatedText::at_time(
                "home_date_at_time",
                LocalDate::weekday(at, long_day(day)),
                LocalDate::time(at, clock.time(at)),
            )),
            title: meeting.title,
            ..Line::default()
        }
    });
    Card {
        link: CardLink::to(guild_id, "/staff-management", "home_manage_team"),
        parts: vec![
            Part {
                title: Some(absences_title),
                lines: first_lines(absences, shown, 1),
            },
            Part {
                title: Some(meetings_title),
                lines: first_lines(meetings, shown, 1),
            },
        ],
        ..Card::default()
    }
}

/// The last changes of the server, whose author a wide block names.
pub fn last_changes(entries: &[AuditEntry], item: &Item, guild_id: &str) -> Card {
    let lines = entries.iter().map(|entry| Line {
        icon: if entry.source == "discord" {
            "message-circle"
        } else if entry.user == BY_ITSELF {
            "cpu"
        } else {
            "user"
        },
        about: Some(About {
            label: translated(&entry.module),
            tone: None,
            when: entry.date_iso.as_ref().map(age).unwrap_or_default(),
        }),
        title: translated(&entry.action),
        aside: (item.col_span >= 2 && !entry.user.is_empty())
            .then(|| text_with("home_by_user", &[("user", &entry.user)])),
        ..Line::default()
    });
    let lines = first_lines(
        lines,
        line_count(USUAL_LINES, 1, item.row_span),
        USUAL_LINES,
    );
    Card {
        link: CardLink::to(guild_id, "/activity", "home_see_all"),
        empty: if lines.is_empty() {
            Empty::new("home_no_activity", None, "")
        } else {
            None
        },
        parts: vec![Part { title: None, lines }],
        ..Card::default()
    }
}

/// `12m`, `3h`, `2j`.
fn age(date: &DateTime<Utc>) -> String {
    let minutes = (Utc::now() - date).num_minutes();
    match minutes {
        ..1 => text("home_rel_now_lower"),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h", minutes / 60),
        _ => text_with("home_short_days", &[("n", &(minutes / 1440).to_string())]),
    }
}

/// `total`: those left to read on every server, more than the block lists.
pub fn notifications(
    unread: &[notification::Model],
    total: i64,
    item: &Item,
    guild_id: &str,
) -> Card {
    let lines = unread.iter().map(|notification| Line {
        dot: match notification.notification_type.as_str() {
            "ERROR" => "danger",
            "WARNING" => "warning",
            _ => "primary",
        },
        title: notification.title.clone(),
        detail: Some(notification.message.clone()),
        reads: Some(format!(
            "{}/home/notifications/{}/read?layout=notifications-{}-{}",
            link_to(guild_id, "/"),
            notification.id,
            item.col_span,
            item.row_span,
        )),
        ..Line::default()
    });
    let lines = first_lines(
        lines,
        line_count(USUAL_LINES, item.col_span, item.row_span),
        USUAL_LINES,
    );
    Card {
        hint: Some(counted(
            total,
            "home_notifications_one",
            "home_notifications_count",
        )),
        link: CardLink::to(guild_id, "/notifications", "home_see_all"),
        empty: if lines.is_empty() {
            Empty::new("home_all_up_to_date", None, "check-circle")
        } else {
            None
        },
        parts: vec![Part { title: None, lines }],
        ..Card::default()
    }
}

/// A server the staff has of its own, linked with this one: `/staff-server`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffServer {
    enabled: bool,
    other_guild_name: Option<String>,
    is_main: bool,
    sync_mode: String,
    #[serde(default)]
    role_mappings: Vec<serde_json::Value>,
}

/// The first of the linked servers.
pub fn staff_server(links: Option<&[StaffServer]>, guild_id: &str) -> Card {
    let card = Card {
        link: CardLink::to(guild_id, "/staff-server", "home_manage"),
        ..Card::default()
    };
    let Some(link) = links.and_then(<[StaffServer]>::first) else {
        return Card {
            empty: Empty::new("home_no_staff_server", Some("home_link_staff_hint"), ""),
            ..card
        };
    };
    let direction = match link.sync_mode.as_str() {
        "MAIN_TO_STAFF" => text("home_sync_main_to_staff"),
        "STAFF_TO_MAIN" => text("home_sync_staff_to_main"),
        "BIDIRECTIONAL" => text("home_sync_bidirectional"),
        other => other.to_string(),
    };
    Card {
        facts: vec![
            Stat::new("home_sync_mode", direction),
            Stat::new(
                "home_mapped_roles",
                short_number(link.role_mappings.len() as i64),
            ),
        ],
        parts: vec![Part {
            title: None,
            lines: vec![Line {
                dot: if link.enabled { "success" } else { "danger" },
                title: link.other_guild_name.clone().unwrap_or_default(),
                badge: Some(Said::new(
                    if link.is_main {
                        "Staff".to_string()
                    } else {
                        text("home_main_label")
                    },
                    "neutral",
                )),
                ..Line::default()
            }],
        }],
        notes: vec![Said::new(
            text(if link.enabled {
                "home_link_active"
            } else {
                "home_link_disabled"
            }),
            "",
        )],
        ..card
    }
}
