//! The inbox: the tickets of a view, the one opened with its conversation, and
//! who opened it. As `Tickets.svelte` and its `TicketInboxList`,
//! `TicketComposer`, `TicketSidePanel`, `TicketProperties` and
//! `TicketMemberPanel`.
mod bot_answers;
mod composer;
mod member_card;
mod opened_ticket;
mod properties;
mod ticket_list;
mod view_menu;
mod wording;

use chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
use bot_answers::{DetailAnswer, ListAnswer, Row, list_at};
use guild_tickets as tickets;
use opened_ticket::{Opened, open};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        answers::route_answers::{path_with, read_answer},
        page::{
            member_visit::Visit,
            page_links::{link_to, query_of},
        },
        writing::translated_texts::{date_and_time, text, text_with},
    },
};
use ticket_list::{ShownRow, VIEWS, ViewEntry, ViewGroup, WORK_VIEWS, is_breached};
use view_menu::{chosen_view, view_groups};
use wording::{age, counted_tickets, initial, tone_of};

pub use wording::status_label;

/// The form of the buttons that act at once.
const DEEDS: &str = "ticket-deeds";

const PAGE_SIZE: usize = 75;

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// The confidential follow-up, as the modules name it.
const WELLBEING_MODULE: &str = "wellbeing";

/// A description longer than that is folded.
const LONG: usize = 220;

/// What a lock lasts, as the bot takes it.
const LOCK_DURATIONS: [(&str, &str); 4] = [
    ("604800000", "e1_tickets_lock_duration_7d"),
    ("2592000000", "e1_tickets_lock_duration_30d"),
    ("7776000000", "e1_tickets_lock_duration_90d"),
    ("", "e1_tickets_lock_duration_permanent"),
];

/// What the address asks: `?view=…&sort=…&q=…&ticket=…&offset=…`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    view: String,
    sort: String,
    q: String,
    ticket: String,
    offset: usize,
}

/// What `ticket_inbox` shows.
#[derive(Serialize)]
pub struct Inbox {
    view: &'static str,
    sort: &'static str,
    query: String,
    /// The list as it is, without a ticket opened.
    list: String,
    /// The page, for the search.
    base: String,
    groups: Vec<ViewGroup>,
    /// The chosen view, in the button that opens the others.
    current: ViewEntry,
    /// `None` when the bot doesn't answer.
    rows: Option<Vec<ShownRow>>,
    count: String,
    sort_label: String,
    sort_link: String,
    empty_title: String,
    more: Option<String>,
    /// The first line: Enter in the search opens it.
    first: Option<String>,
    opened: Option<Opened>,
    /// Asked for but unreadable.
    is_lost: bool,
}

/// Who reads the page, and what the panel shows of the server.
pub struct Reader<'a> {
    pub sees_members: bool,
    pub guild_name: &'a str,
    pub state: &'a Overview,
}

pub async fn load(visit: &Visit, reader: Reader<'_>, zone: &Tz, asked: Asked) -> Inbox {
    let guild = visit.guild_id();
    let view = VIEWS
        .into_iter()
        .find(|each| *each == asked.view)
        .unwrap_or("open");
    let sort = if asked.sort == "oldest" {
        "oldest"
    } else {
        "newest"
    };
    let query = asked.q.trim().to_string();
    let wanted = if is_id(&asked.ticket) {
        asked.ticket.clone()
    } else {
        String::new()
    };
    let list_path = format!(
        "/tickets?limit={PAGE_SIZE}&offset={}&view={view}&sort={sort}{}",
        asked.offset,
        if query.is_empty() {
            String::new()
        } else {
            format!("&q={}", urlencoding::encode(&query))
        }
    );
    let (answer, detail) = tokio::join!(list_at(visit, &list_path), async {
        if wanted.is_empty() {
            None
        } else {
            read_ticket(visit, &wanted).await
        }
    });
    let address = |values: &[(&str, &str)]| {
        let mut all = vec![
            ("view", if view == "open" { "" } else { view }),
            ("sort", if sort == "newest" { "" } else { sort }),
            ("q", query.as_str()),
        ];
        for &(name, value) in values {
            all.retain(|(each, _)| *each != name);
            all.push((name, value));
        }
        link_to(guild, &format!("{PATH}{}", query_of(&all)))
    };
    let config = answer.as_ref().map(|answer| &answer.config);
    let groups = view_groups(guild, answer.as_ref(), view, sort, &query);
    let current = chosen_view(&groups, view);

    let tickets = listed_tickets(answer.as_ref(), detail.as_ref(), asked.offset);
    let rows = answer.as_ref().map(|_| {
        tickets
            .iter()
            .map(|row| shown_row(row, &wanted, address(&[("ticket", &row.id)]), zone))
            .collect::<Vec<_>>()
    });
    let shown = rows.as_ref().map_or(0, Vec::len);
    let more = answer
        .as_ref()
        .filter(|answer| answer.pagination.has_more)
        .and_then(|answer| answer.pagination.next_offset)
        .map(|next| address(&[("offset", &next.to_string()), ("ticket", &wanted)]));
    let known_tags = known_tags(&tickets);
    let first = tickets.first().map(|row| address(&[("ticket", &row.id)]));
    let is_lost = !wanted.is_empty() && detail.is_none();
    let opened = match detail {
        Some(detail) => {
            let row = answer.as_ref().and_then(|answer| {
                let id = &detail.ticket.row.id;
                answer.tickets.iter().find(|row| row.id == *id).cloned()
            });
            Some(
                open(
                    visit,
                    &reader,
                    zone,
                    detail,
                    row,
                    config,
                    known_tags,
                    &address(&[]),
                )
                .await,
            )
        }
        None => None,
    };
    Inbox {
        view,
        sort,
        query: query.clone(),
        list: address(&[]),
        base: link_to(guild, PATH),
        groups,
        current,
        rows,
        count: counted_tickets(shown),
        sort_label: sort_label(sort),
        sort_link: address(&[
            ("sort", if sort == "oldest" { "" } else { "oldest" }),
            ("ticket", &wanted),
        ]),
        empty_title: text(if WORK_VIEWS.contains(&view) {
            "th_empty_done"
        } else {
            "th_empty"
        }),
        more,
        first,
        opened,
        is_lost,
    }
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

async fn read_ticket(visit: &Visit, id: &str) -> Option<DetailAnswer> {
    read_answer::<DetailAnswer>(async {
        tickets::handling::ticket_sheet::read(
            visit.engine(),
            visit.member.clone(),
            path_with("ticket_id", id)?,
        )
        .await
    })
    .await
}

/// A ticket just closed or taken may leave the view: it stays on top, opened,
/// until another is chosen.
fn listed_tickets(
    answer: Option<&ListAnswer>,
    detail: Option<&DetailAnswer>,
    offset: usize,
) -> Vec<Row> {
    let mut tickets = answer
        .map(|answer| answer.tickets.clone())
        .unwrap_or_default();
    if let Some(detail) = detail
        && !tickets.iter().any(|row| row.id == detail.ticket.row.id)
        && answer.is_some()
        && offset == 0
    {
        let mut row = detail.ticket.row.clone();
        row.sla = None;
        tickets.insert(0, row);
    }
    tickets
}

fn shown_row(row: &Row, opened: &str, link: String, zone: &Tz) -> ShownRow {
    ShownRow {
        id: row.id.clone(),
        link,
        is_on: row.id == opened,
        avatar: row
            .user_avatar
            .clone()
            .filter(|url| url.starts_with(DISCORD_IMAGES)),
        initial: initial(&row.username),
        tone: tone_of(&row.status),
        name: format!("@{}", row.username),
        age: age(row.last_member_message_at.or(row.created_at)),
        created: row
            .created_at
            .map(|at| date_and_time(&at, zone))
            .unwrap_or_default(),
        is_breached: is_breached(row),
        subject: [row.ticket_type_label.as_deref(), row.reason.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        status: status_label(&row.status),
        priority: match row.priority.as_deref() {
            Some("URGENT") => Some(text("th_priority_urgent")),
            Some("HIGH") => Some(text("th_priority_high")),
            _ => None,
        },
    }
}

fn known_tags(tickets: &[Row]) -> Vec<String> {
    let mut all: Vec<String> = tickets.iter().flat_map(|row| row.tags.clone()).collect();
    all.sort();
    all.dedup();
    all
}

fn sort_label(sort: &str) -> String {
    text_with(
        "tkt2_sort",
        &[(
            "mode",
            &text(if sort == "oldest" {
                "tkt2_sort_oldest"
            } else {
                "tkt2_sort_newest"
            }),
        )],
    )
}
