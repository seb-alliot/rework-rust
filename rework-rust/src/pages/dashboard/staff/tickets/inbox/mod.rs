//! The inbox: the tickets of a view, the one opened with its conversation, and
//! who opened it. As `Tickets.svelte` and its `TicketInboxList`,
//! `TicketComposer`, `TicketSidePanel`, `TicketProperties` and
//! `TicketMemberPanel`.
mod bot_answers;
mod composer;
mod member_card;
mod opened_ticket;
mod properties;
mod side_answers;
mod ticket_ends;
mod ticket_list;
mod view_menu;
mod wording;

use std::collections::BTreeSet;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::PATH;
use bot_answers::{DetailAnswer, Row, list_at};
use dashboard_frame::{
    layout::page_frame::Overview,
    visit::{member_visit::Visit, network_origins::NetworkOrigins},
};
use guild_tickets as tickets;
use opened_ticket::{Around, Opened, open};
use ticket_list::{ShownRow, VIEWS, ViewEntry, ViewGroup, WORK_VIEWS, is_breached};
use tools::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::{link_to, query_of},
    writing::translated_texts::{text, text_with},
};
use view_menu::{chosen_view, view_groups};
use wording::counted_tickets;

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

/// The view shown, whose links keep what they don't change.
struct Shown<'a> {
    guild_id: &'a str,
    view: &'static str,
    sort: &'static str,
    query: &'a str,
}

impl<'a> Shown<'a> {
    fn of(guild_id: &'a str, asked: &'a Asked) -> Self {
        let view = VIEWS.into_iter().find(|each| *each == asked.view);
        let is_oldest_first = asked.sort == "oldest";
        Self {
            guild_id,
            view: view.unwrap_or("open"),
            sort: if is_oldest_first { "oldest" } else { "newest" },
            query: asked.q.trim(),
        }
    }

    fn address(&self, values: &[(&str, &str)]) -> String {
        let kept = [
            ("view", if self.view == "open" { "" } else { self.view }),
            ("sort", if self.sort == "newest" { "" } else { self.sort }),
            ("q", self.query),
        ];
        let is_changed = |name: &str| values.iter().any(|(changed, _)| *changed == name);
        let kept = kept.into_iter().filter(|(name, _)| !is_changed(name));
        let all: Vec<_> = kept.chain(values.iter().copied()).collect();
        link_to(self.guild_id, &format!("{PATH}{}", query_of(&all)))
    }

    fn list_path(&self, offset: usize) -> String {
        let (view, sort) = (self.view, self.sort);
        let mut path =
            format!("/tickets?limit={PAGE_SIZE}&offset={offset}&view={view}&sort={sort}");
        if !self.query.is_empty() {
            path.push_str("&q=");
            path.push_str(&runique::urlencoding::encode(self.query));
        }
        path
    }
}

/// Who reads the page, and what the panel shows of the server.
struct Reader<'a> {
    visit: &'a Visit,
    state: &'a Overview,
    zone: &'a Tz,
    sees_members: bool,
}

pub async fn load(visit: &Visit, state: &Overview, zone: &Tz, asked: Asked) -> Inbox {
    let guild = visit.guild_id();
    let shown = Shown::of(guild, &asked);
    let Shown {
        view, sort, query, ..
    } = shown;
    let wanted = Some(asked.ticket.as_str()).filter(|id| is_id(id));
    let list_path = shown.list_path(asked.offset);
    let (mut answer, detail) = tokio::join!(list_at(visit, &list_path), async {
        read_ticket(visit, wanted?).await
    });
    let wanted = wanted.unwrap_or_default();
    let groups = view_groups(guild, answer.as_ref(), view, sort, query);
    let current = chosen_view(&groups, view);
    if let Some(answer) = &mut answer
        && let Some(detail) = &detail
        && asked.offset == 0
    {
        keep_opened(&mut answer.tickets, detail);
    }
    let mut known_tags = BTreeSet::new();
    let mut sla = None;
    let opened_id = detail.as_ref().map(|detail| &detail.ticket.row.id);
    let mut rows = None;
    let (mut config, mut next) = (None, None);
    if let Some(answer) = answer {
        let is_shared = |row: &Row| row.origin_guild_id.is_some();
        let origins = if answer.tickets.iter().any(is_shared) {
            NetworkOrigins::read(visit).await
        } else {
            NetworkOrigins::default()
        };
        let shown_row = |mut row: Row| {
            known_tags.append(&mut std::mem::take(&mut row.tags).into_iter().collect());
            let is_on = row.id == wanted;
            let is_breached = is_breached(&row);
            if Some(&row.id) == opened_id {
                sla = row.sla.take();
            }
            let link = shown.address(&[("ticket", &row.id)]);
            ShownRow::of(row, is_on, is_breached, link, (zone, &origins))
        };
        rows = Some(
            answer
                .tickets
                .into_iter()
                .map(shown_row)
                .collect::<Vec<_>>(),
        );
        let pagination = answer.pagination;
        next = pagination.next_offset.filter(|_| pagination.has_more);
        config = Some(answer.config);
    }
    let is_lost = !wanted.is_empty() && detail.is_none();
    let list = shown.address(&[]);
    let opened = match detail {
        Some(detail) => {
            let reader = Reader {
                visit,
                state,
                zone,
                sees_members: visit.member.access.can_manage_settings()
                    || state.may_view("members"),
            };
            let around = Around {
                config,
                sla,
                known_tags,
                list: &list,
            };
            Some(open(&reader, detail, around).await)
        }
        None => None,
    };
    Inbox {
        view,
        sort,
        query: query.to_string(),
        base: link_to(guild, PATH),
        groups,
        current,
        count: counted_tickets(rows.as_ref().map_or(0, Vec::len)),
        sort_label: sort_label(sort),
        sort_link: shown.address(&[
            ("sort", if sort == "oldest" { "" } else { "oldest" }),
            ("ticket", wanted),
        ]),
        empty_title: text(if WORK_VIEWS.contains(&view) {
            "th_empty_done"
        } else {
            "th_empty"
        }),
        more: next.map(|next| shown.address(&[("offset", &next.to_string()), ("ticket", wanted)])),
        first: rows
            .as_ref()
            .and_then(|rows| Some(rows.first()?.link.clone())),
        rows,
        opened,
        is_lost,
        list,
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
fn keep_opened(tickets: &mut Vec<Row>, detail: &DetailAnswer) {
    let opened = &detail.ticket.row;
    if !tickets.iter().any(|row| row.id == opened.id) {
        let row = Row {
            sla: None,
            ..opened.clone()
        };
        tickets.insert(0, row);
    }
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
