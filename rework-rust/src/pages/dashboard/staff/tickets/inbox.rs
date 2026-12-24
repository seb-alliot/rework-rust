//! The inbox: the tickets of a view, the one opened with its conversation, and
//! who opened it. As `Tickets.svelte` and its `TicketInboxList`,
//! `TicketComposer`, `TicketSidePanel`, `TicketProperties` and
//! `TicketMemberPanel`.
use chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::prelude::*;

use super::PATH;
use crate::guild::members::member_profile;
use crate::guild::tickets;
use crate::guild::wellbeing;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame::Overview,
    shared::{
        boost_badges::BoostBadge,
        discord_conversation::{Conversation, ShownMessage},
        list_pins::{PinLists, Pins},
        member_visit::Visit,
        page_links::{link_to, query_of, server_sheet},
        translated_texts::{date_and_time, day, text, text_with},
    },
    staff::planning::clock::short_day,
};
use crate::settings::SETTINGS;

/// The form of the buttons that act at once.
const DEEDS: &str = "ticket-deeds";
const PAGE_SIZE: usize = 75;
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";
const VIEWS: [&str; 8] = [
    "open",
    "unassigned",
    "mine",
    "waiting_staff",
    "breached",
    "pending",
    "closed",
    "all",
];
/// The confidential follow-up, as the modules name it.
const WELLBEING_MODULE: &str = "wellbeing";
/// The views of work to do: empty, they are done.
const WORK_VIEWS: [&str; 5] = ["open", "mine", "unassigned", "waiting_staff", "breached"];
/// A description longer than that is folded.
const LONG: usize = 220;
/// Who opened a ticket: their other tickets shown.
const OTHERS: usize = 6;
const ROLES_SHOWN: usize = 12;
/// What a lock lasts, as the bot takes it.
const LOCK_DURATIONS: [(&str, &str); 4] = [
    ("604800000", "e1_tickets_lock_duration_7d"),
    ("2592000000", "e1_tickets_lock_duration_30d"),
    ("7776000000", "e1_tickets_lock_duration_90d"),
    ("", "e1_tickets_lock_duration_permanent"),
];
const PRIORITIES: [(&str, &str); 4] = [
    ("LOW", "th_priority_low"),
    ("NORMAL", "th_priority_normal"),
    ("HIGH", "th_priority_high"),
    ("URGENT", "th_priority_urgent"),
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

/// `GET /tickets`.
#[derive(Deserialize)]
struct ListAnswer {
    tickets: Vec<Row>,
    #[serde(default)]
    config: PageConfig,
    #[serde(default)]
    views: HashMap<String, i64>,
    #[serde(default)]
    pagination: Pagination,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Pagination {
    has_more: bool,
    next_offset: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PageConfig {
    ticket_sla_first_response_minutes: Option<i64>,
    ticket_sla_resolution_hours: Option<i64>,
    ticket_allow_overclaim: Option<bool>,
    ticket_overclaim_permission: Option<String>,
    ticket_reply_profiles: Option<Vec<ReplyProfile>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReplyProfile {
    id: String,
    name: String,
    avatar_url: Option<String>,
}

/// A line of the inbox, and the start of a ticket's detail.
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Row {
    id: String,
    user_id: String,
    username: String,
    reason: Option<String>,
    status: String,
    claimed_by_id: Option<String>,
    claimed_by_name: Option<String>,
    transcript_id: Option<String>,
    created_at: Option<DateTime<Utc>>,
    ticket_type_label: Option<String>,
    priority: Option<String>,
    tags: Vec<String>,
    last_member_message_at: Option<DateTime<Utc>>,
    user_avatar: Option<String>,
    sla: Option<Sla>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Sla {
    first_response: Option<Clock>,
    resolution: Option<Clock>,
    worst: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Clock {
    status: String,
    due_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
}

/// `GET /tickets/{id}`.
#[derive(Deserialize)]
struct DetailAnswer {
    ticket: Detail,
    #[serde(flatten)]
    conversation: Conversation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    row: Row,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    channel_id: Option<String>,
    #[serde(default)]
    channel_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    reviewed_by_name: Option<String>,
    #[serde(default)]
    rejection_reason: Option<String>,
    #[serde(default)]
    restore_count: i64,
    /// `None`: reopened as often as asked.
    #[serde(default = "usual_reopen_max")]
    reopen_max: Option<i64>,
    #[serde(default)]
    deletion_locked: bool,
    #[serde(default)]
    deletion_locked_until: Option<DateTime<Utc>>,
    #[serde(default)]
    deletion_locked_by_name: Option<String>,
}

fn usual_reopen_max() -> Option<i64> {
    Some(3)
}

/// `/tickets/agents`.
#[derive(Deserialize)]
struct Agents {
    agents: Vec<Agent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Agent {
    id: String,
    name: String,
    #[serde(default)]
    open_tickets: i64,
}

/// `/tickets/macros`.
#[derive(Deserialize)]
struct Macros {
    macros: Vec<Macro>,
}

#[derive(Deserialize)]
struct Macro {
    name: String,
    content: String,
    #[serde(default)]
    active: Option<bool>,
}

/// `/members/{id}`: what the panel reads of it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MemberCase {
    profile: Option<Profile>,
    roles: Vec<Role>,
    sanctions: Vec<Sanction>,
    boost: Option<Boost>,
    server_tag: Option<ServerTag>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Profile {
    username: Option<String>,
    global_name: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    banner_url: Option<String>,
    accent_color: Option<i64>,
    account_created_at: Option<DateTime<Utc>>,
    guild_joined_at: Option<DateTime<Utc>>,
    pronouns: Option<String>,
    staff_grade: Option<String>,
    moderator_note: Option<String>,
    is_on_server: bool,
}

#[derive(Deserialize)]
struct Role {
    name: String,
    #[serde(default)]
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sanction {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    reason: String,
    created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    archived_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boost {
    boosting_since: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct ServerTag {
    #[serde(skip_serializing)]
    guild_id: String,
    tag: String,
    badge_url: Option<String>,
    /// The sheet of the server it comes from.
    #[serde(skip_deserializing)]
    sheet: Option<String>,
}

/// `/members/{id}/summary`.
#[derive(Deserialize)]
struct SummaryAnswer {
    summary: Summary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    #[serde(default)]
    signals: Vec<Signal>,
    support: Support,
}

#[derive(Deserialize)]
struct Signal {
    label: String,
    tone: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Support {
    tickets: i64,
    average_rating: Option<f64>,
}

/// `/wellbeing/status`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct WellbeingStatus {
    enabled: bool,
    is_team_member: bool,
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

#[derive(Serialize)]
struct ViewGroup {
    title: String,
    entries: Vec<ViewEntry>,
}

#[derive(Serialize, Clone)]
struct ViewEntry {
    value: &'static str,
    label: String,
    count: Option<i64>,
    link: String,
    is_on: bool,
}

#[derive(Serialize)]
struct ShownRow {
    id: String,
    link: String,
    is_on: bool,
    avatar: Option<String>,
    initial: String,
    /// The colour of its status: `ok`, `warn`, `info`, `bad`, `lost`, `off`.
    tone: &'static str,
    name: String,
    age: String,
    created: String,
    is_breached: bool,
    subject: String,
    status: String,
    priority: Option<String>,
}

#[derive(Serialize)]
struct Opened {
    id: String,
    /// Where what is done with it is sent.
    writes: String,
    title: String,
    status: String,
    status_label: String,
    tone: &'static str,
    mode: Option<String>,
    lock: Option<String>,
    is_locked: bool,
    claims: bool,
    overclaims: bool,
    closes: bool,
    /// Closed or archived, with a channel still there.
    reopens: bool,
    is_archived: bool,
    is_pending: bool,
    rejected: Option<Rejected>,
    has_member: bool,
    messages: Vec<ShownMessage>,
    composer: Option<Composer>,
    is_closed: bool,
    side: Option<Side>,
    restore: Option<Restore>,
    lock_durations: Vec<Offered>,
}

#[derive(Serialize)]
struct Rejected {
    notice: String,
    reason: Option<String>,
}

#[derive(Serialize)]
struct Composer {
    me: Identity,
    profiles: Vec<Identity>,
    macros: Vec<ShownMacro>,
}

#[derive(Serialize)]
struct Identity {
    id: String,
    name: String,
    avatar: Option<String>,
    initial: String,
    reply_as: String,
}

#[derive(Serialize)]
struct ShownMacro {
    name: String,
    content: String,
}

#[derive(Serialize)]
struct Restore {
    label: String,
    is_off: bool,
    reason: String,
    limits: Option<String>,
}

#[derive(Serialize)]
struct Offered {
    value: &'static str,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Side {
    name: String,
    handle: String,
    avatar: String,
    assignee: Vec<Choice>,
    may_assign: bool,
    priorities: Vec<Choice>,
    tags: Vec<Tag>,
    tags_json: String,
    known_tags: Vec<String>,
    opened: Option<(String, String)>,
    deadlines: Vec<Deadline>,
    kind: Option<String>,
    channel: Option<String>,
    mode: Option<String>,
    description: Option<String>,
    is_long: bool,
    wellbeing: Option<Transfer>,
    pins: Option<Pins>,
    transcript: Option<String>,
    rename: Option<String>,
    member: Member,
}

/// Into the confidential follow-up of the wellbeing team.
#[derive(Serialize)]
struct Transfer {
    /// The ticket still open, which then closes.
    closes: bool,
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Tag {
    tag: String,
    label: String,
}

#[derive(Serialize)]
struct Deadline {
    label: String,
    text: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Member {
    banner: Option<String>,
    color: String,
    avatar: String,
    has_left: bool,
    grade: Option<String>,
    name: String,
    tag: Option<ServerTag>,
    boost: Option<BoostBadge>,
    handle: String,
    signals: Vec<(String, String)>,
    joined: String,
    created: String,
    roles_title: String,
    roles: Vec<(String, String)>,
    more_roles: Option<String>,
    record: Option<Record>,
    support: Option<(String, Option<String>)>,
    others: Vec<Other>,
    note: Option<String>,
    file: Option<String>,
}

#[derive(Serialize)]
struct Record {
    counts: Vec<(i64, String)>,
    recent: Vec<(String, String, String)>,
}

#[derive(Serialize)]
struct Other {
    title: String,
    status: String,
    is_active: bool,
    date: String,
    link: String,
    opens_new: bool,
    action: String,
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
            read_answer::<DetailAnswer>(async {
                tickets::ticket_sheet::read(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("ticket_id", &wanted)?,
                )
                .await
            })
            .await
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
    let counts = answer.as_ref().map(|answer| &answer.views);
    let count_of = |each: &str| counts.and_then(|counts| counts.get(each).copied());
    let config = answer.as_ref().map(|answer| &answer.config);
    let sla_configured = config.is_some_and(|config| {
        config.ticket_sla_first_response_minutes.unwrap_or(0) != 0
            || config.ticket_sla_resolution_hours.unwrap_or(0) != 0
    });
    let entry = |value: &'static str, label: &str, count: Option<i64>| ViewEntry {
        value,
        label: text(label),
        count,
        link: link_to(
            guild,
            &format!(
                "{PATH}{}",
                query_of(&[
                    ("view", if value == "open" { "" } else { value }),
                    ("sort", if sort == "newest" { "" } else { sort }),
                    ("q", &query),
                ])
            ),
        ),
        is_on: value == view,
    };
    let mut watch = Vec::new();
    if sla_configured {
        watch.push(entry("breached", "th_view_breached", count_of("breached")));
    }
    if count_of("pending").unwrap_or(0) > 0 || view == "pending" {
        watch.push(entry("pending", "th_view_pending", count_of("pending")));
    }
    let groups: Vec<ViewGroup> = [
        (
            "tkt2_group_queue",
            vec![
                entry("open", "th_view_open", count_of("open")),
                entry("unassigned", "th_view_unassigned", count_of("unassigned")),
                entry("mine", "th_view_mine", count_of("mine")),
                entry(
                    "waiting_staff",
                    "th_view_waiting",
                    count_of("waiting_staff"),
                ),
            ],
        ),
        ("tkt2_group_watch", watch),
        (
            "tkt2_group_archive",
            vec![
                entry("closed", "th_view_closed", None),
                entry("all", "th_view_all", None),
            ],
        ),
    ]
    .into_iter()
    .filter(|(_, entries)| !entries.is_empty())
    .map(|(title, entries)| ViewGroup {
        title: text(title),
        entries,
    })
    .collect();
    let current = groups
        .iter()
        .flat_map(|group| group.entries.iter())
        .find(|entry| entry.is_on)
        .cloned()
        .unwrap_or_else(|| ViewEntry {
            value: view,
            label: text("th_views"),
            count: None,
            link: String::new(),
            is_on: true,
        });

    // A ticket just closed or taken may leave the view: it stays on top,
    // opened, until another is chosen.
    let mut tickets = answer
        .as_ref()
        .map(|answer| answer.tickets.clone())
        .unwrap_or_default();
    if let Some(detail) = &detail
        && !tickets.iter().any(|row| row.id == detail.ticket.row.id)
        && answer.is_some()
        && asked.offset == 0
    {
        let mut row = detail.ticket.row.clone();
        row.sla = None;
        tickets.insert(0, row);
    }
    let rows = answer.as_ref().map(|_| {
        tickets
            .iter()
            .map(|row| ShownRow {
                id: row.id.clone(),
                link: address(&[("ticket", &row.id)]),
                is_on: row.id == wanted,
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
            })
            .collect::<Vec<_>>()
    });
    let shown = rows.as_ref().map_or(0, Vec::len);
    let more = answer
        .as_ref()
        .filter(|answer| answer.pagination.has_more)
        .and_then(|answer| answer.pagination.next_offset)
        .map(|next| address(&[("offset", &next.to_string()), ("ticket", &wanted)]));
    let known_tags: Vec<String> = {
        let mut all: Vec<String> = tickets.iter().flat_map(|row| row.tags.clone()).collect();
        all.sort();
        all.dedup();
        all
    };
    let first = tickets.first().map(|row| address(&[("ticket", &row.id)]));
    let list_row = |id: &str| {
        answer
            .as_ref()
            .and_then(|answer| answer.tickets.iter().find(|row| row.id == id).cloned())
    };
    let is_lost = !wanted.is_empty() && detail.is_none();
    let opened = match detail {
        Some(detail) => {
            let row = list_row(&detail.ticket.row.id);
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
        sort_label: text_with(
            "tkt2_sort",
            &[(
                "mode",
                &text(if sort == "oldest" {
                    "tkt2_sort_oldest"
                } else {
                    "tkt2_sort_newest"
                }),
            )],
        ),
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

#[allow(clippy::too_many_arguments)]
async fn open(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    answer: DetailAnswer,
    row: Option<Row>,
    config: Option<&PageConfig>,
    known_tags: Vec<String>,
    list: &str,
) -> Opened {
    let DetailAnswer {
        ticket: detail,
        conversation,
    } = answer;
    let ticket = &detail.row;
    let me = &visit.member.session;
    let status = ticket.status.as_str();
    let is_active = matches!(status, "OPEN" | "CLAIMED");
    let is_done = matches!(status, "CLOSED" | "ARCHIVED");
    let has_channel = detail
        .channel_id
        .as_deref()
        .is_some_and(|id| !id.is_empty());
    // A lock whose end is past no longer holds, whatever the flag says.
    let lock = detail
        .deletion_locked
        .then_some(detail.deletion_locked_until)
        .filter(|until| until.is_none_or(|until| until > Utc::now()));
    let lock_text = lock.map(|until| {
        let mut parts = vec![
            text("e1_tickets_lock_banner"),
            match until {
                Some(until) => text_with("e1_tickets_lock_until", &[("date", &day(&until, zone))]),
                None => text("e1_tickets_lock_permanent"),
            },
        ];
        if let Some(name) = detail
            .deletion_locked_by_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            parts.push(text_with("e1_tickets_lock_by", &[("name", name)]));
        }
        parts.join(" · ")
    });
    let overclaims = status == "CLAIMED"
        && ticket.claimed_by_id.as_deref() != Some(me.user_id.as_str())
        && config
            .and_then(|config| config.ticket_allow_overclaim)
            .unwrap_or(true)
        && config.and_then(|config| config.ticket_overclaim_permission.as_deref()) != Some("NONE");
    let mode = detail
        .mode
        .as_deref()
        .filter(|mode| *mode != "CHANNEL")
        .map(|mode| {
            text(if mode == "DM" {
                "e1_tickets_mode_dm"
            } else {
                "e1_tickets_mode_thread"
            })
        });
    let title = [
        ticket.reason.as_deref(),
        ticket.ticket_type_label.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|part| !part.is_empty())
    .map(str::to_string)
    .unwrap_or_else(|| {
        let name = if ticket.username.is_empty() {
            text("e1_tickets_user_fallback")
        } else {
            ticket.username.clone()
        };
        format!("@{name}")
    });
    let restore_max = detail.reopen_max;
    let restore = (ticket.transcript_id.is_some() && is_done).then(|| {
        let left = restore_max.map(|max| max - detail.restore_count);
        Restore {
            label: match (restore_max, left) {
                (Some(max), Some(left)) => text_with(
                    "e1_tickets_btn_restore",
                    &[("left", &left.to_string()), ("max", &max.to_string())],
                ),
                _ => text("e1_tickets_btn_restore_unlimited"),
            },
            is_off: left.is_some_and(|left| left <= 0),
            reason: restore_max
                .map(|max| {
                    text_with(
                        "e1_tickets_restore_limit_tooltip",
                        &[("max", &max.to_string())],
                    )
                })
                .unwrap_or_default(),
            limits: restore_max.map(|max| {
                text_with(
                    "e1_tickets_restore_limits_title",
                    &[
                        ("remaining", &(max - detail.restore_count).to_string()),
                        ("max", &max.to_string()),
                    ],
                )
            }),
        }
    });
    let composer = is_active.then(|| {
        let me_name = me.username.clone();
        let my_avatar = me
            .avatar
            .as_deref()
            .map(|hash| {
                let format = if hash.starts_with("a_") { "gif" } else { "png" };
                format!("{DISCORD_IMAGES}avatars/{}/{hash}.{format}", me.user_id)
            })
            .unwrap_or_else(|| default_avatar(&me.user_id));
        (me_name, my_avatar)
    });
    let messages = conversation.shown(zone);
    let has_member = !ticket.user_id.is_empty();
    let side = if has_member {
        Some(side_of(visit, reader, zone, &detail, row.as_ref(), known_tags, list).await)
    } else {
        None
    };
    let composer = match composer {
        Some((name, avatar)) => {
            let macros =
                read_answer::<Macros>(tickets::macros::read(visit.engine(), visit.member.clone()))
                    .await;
            let variables = [
                ("user", format!("<@{}>", ticket.user_id)),
                ("staff", name.clone()),
                ("ticket_id", ticket.id.clone()),
                (
                    "ticket_type",
                    ticket.ticket_type_label.clone().unwrap_or_default(),
                ),
                (
                    "ticket_channel",
                    detail
                        .channel_id
                        .as_deref()
                        .filter(|id| !id.is_empty())
                        .map(|id| format!("<#{id}>"))
                        .unwrap_or_default(),
                ),
                ("server", reader.guild_name.to_string()),
            ];
            let fill = |content: &str| {
                variables
                    .iter()
                    .fold(content.to_string(), |content, (key, value)| {
                        content.replace(&format!("{{{key}}}"), value)
                    })
            };
            let me_identity = Identity {
                id: String::new(),
                initial: initial(&name),
                reply_as: text_with("tkt2_reply_as", &[("name", &text("tickets_reply_as_me"))]),
                name,
                avatar: Some(avatar),
            };
            Some(Composer {
                me: me_identity,
                profiles: config
                    .and_then(|config| config.ticket_reply_profiles.as_ref())
                    .map(|profiles| {
                        profiles
                            .iter()
                            .map(|profile| Identity {
                                id: profile.id.clone(),
                                initial: initial(&profile.name),
                                reply_as: text_with("tkt2_reply_as", &[("name", &profile.name)]),
                                name: profile.name.clone(),
                                avatar: profile.avatar_url.clone(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                macros: macros
                    .map(|macros| {
                        macros
                            .macros
                            .into_iter()
                            .filter(|each| each.active != Some(false))
                            .map(|each| ShownMacro {
                                name: each.name,
                                content: fill(&each.content),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        }
        None => None,
    };
    Opened {
        id: ticket.id.clone(),
        writes: written_at(visit, &ticket.id),
        title,
        status: ticket.status.clone(),
        status_label: status_label(status),
        tone: tone_of(status),
        mode,
        is_locked: lock_text.is_some(),
        lock: lock_text,
        claims: status == "OPEN",
        overclaims,
        closes: is_active,
        reopens: is_done && has_channel,
        is_archived: status == "ARCHIVED",
        is_pending: status == "PENDING",
        rejected: (status == "REJECTED").then(|| Rejected {
            notice: text_with(
                "e1_tickets_rejected_notice",
                &[(
                    "name",
                    detail
                        .reviewed_by_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .unwrap_or("-"),
                )],
            ),
            reason: detail
                .rejection_reason
                .as_deref()
                .filter(|reason| !reason.is_empty())
                .map(|reason| text_with("e1_tickets_rejected_reason", &[("reason", reason)])),
        }),
        has_member,
        messages,
        composer,
        is_closed: is_done,
        side,
        restore,
        lock_durations: LOCK_DURATIONS
            .into_iter()
            .map(|(value, label)| Offered {
                value,
                label: text(label),
                is_on: value == "2592000000",
            })
            .collect(),
    }
}

fn written_at(visit: &Visit, ticket_id: &str) -> String {
    format!("{}/inbox/{ticket_id}", link_to(visit.guild_id(), PATH))
}

async fn list_at(visit: &Visit, path: &str) -> Option<ListAnswer> {
    read_answer(async {
        tickets::inbox::read(visit.engine(), visit.member.clone(), query_in(path)?).await
    })
    .await
}

/// Discord is asked for every member of the server: on a large one that lasts
/// longer than the page waits. Read apart, it still ends, and is kept for the
/// next ticket opened.
async fn agents_of(visit: &Visit) -> Option<Agents> {
    let reading = tokio::spawn(tickets::agents::read(visit.engine(), visit.member.clone()));
    read_answer(async { reading.await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR) }).await
}

async fn side_of(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    detail: &Detail,
    row: Option<&Row>,
    known_tags: Vec<String>,
    list: &str,
) -> Side {
    let ticket = &detail.row;
    let user_id = ticket.user_id.as_str();
    let timezone = zone.name();
    let case_path = format!("/members/{user_id}");
    let summary_path = format!(
        "/members/{user_id}/summary?days=90&tz={}",
        urlencoding::encode(timezone)
    );
    // The inbox's search takes the member's id: their tickets, whatever their status.
    let others_path = format!(
        "/tickets?view=all&q={}&limit=8",
        urlencoding::encode(user_id)
    );
    let status = ticket.status.as_str();
    // The bot refuses the cell's API while its module is off.
    let may_transfer =
        matches!(status, "OPEN" | "CLAIMED" | "CLOSED") && !reader.state.is_off(WELLBEING_MODULE);
    let (agents, case, summary, others, wellbeing, pins) = tokio::join!(
        agents_of(visit),
        async {
            if reader.sees_members {
                visit.ask_bot::<MemberCase>(&case_path).await
            } else {
                None
            }
        },
        read_answer::<SummaryAnswer>(async {
            member_profile::read_summary(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", user_id)?,
                query_in(&summary_path)?,
            )
            .await
        }),
        list_at(visit, &others_path),
        async {
            if may_transfer {
                read_answer::<WellbeingStatus>(wellbeing::status::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        PinLists::load(visit, reader.state, "tickets"),
    );
    let is_active = matches!(status, "OPEN" | "CLAIMED");
    let profile = case.as_ref().and_then(|case| case.profile.as_ref());
    let shown_name = profile
        .and_then(|profile| {
            [
                profile.display_name.as_deref(),
                profile.global_name.as_deref(),
            ]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
        })
        .map(str::to_string);
    let name = shown_name.unwrap_or_else(|| ticket.username.clone());
    let since = profile
        .and_then(|profile| profile.guild_joined_at)
        .map(|at| month_and_year(&at, zone));
    let handle = match since {
        Some(since) => format!(
            "@{} · {}",
            ticket.username,
            text_with("tkt2_member_since", &[("date", &since)])
        ),
        None => format!("@{}", ticket.username),
    };
    let avatar = ticket
        .user_avatar
        .clone()
        .filter(|url| url.starts_with(DISCORD_IMAGES))
        .unwrap_or_else(|| default_avatar(user_id));

    // The person in charge.
    let mut assignee = vec![Choice {
        value: String::new(),
        label: text("th_nobody"),
        is_on: ticket.claimed_by_id.is_none(),
    }];
    let agents = agents.map(|agents| agents.agents).unwrap_or_default();
    if let Some(id) = &ticket.claimed_by_id
        && !agents.iter().any(|agent| &agent.id == id)
    {
        assignee.push(Choice {
            value: id.clone(),
            label: ticket.claimed_by_name.clone().unwrap_or_else(|| id.clone()),
            is_on: true,
        });
    }
    for agent in &agents {
        let load = if agent.open_tickets > 0 {
            format!(
                " · {}",
                text_with(
                    "th_agent_load",
                    &[("count", &agent.open_tickets.to_string())]
                )
            )
        } else {
            String::new()
        };
        assignee.push(Choice {
            value: agent.id.clone(),
            label: format!("{}{load}", agent.name),
            is_on: ticket.claimed_by_id.as_deref() == Some(agent.id.as_str()),
        });
    }
    let priority = ticket.priority.as_deref().unwrap_or("NORMAL");
    let tags = &ticket.tags;
    let sla = row.and_then(|row| row.sla.as_ref());
    let deadlines = [
        (
            "th_sla_first",
            sla.and_then(|sla| sla.first_response.as_ref()),
        ),
        (
            "th_sla_resolution",
            sla.and_then(|sla| sla.resolution.as_ref()),
        ),
    ]
    .into_iter()
    .filter_map(|(label, clock)| {
        clock.map(|clock| {
            let (shown, tone) = describe(clock);
            Deadline {
                label: text(label),
                text: shown,
                tone,
            }
        })
    })
    .collect();
    let description = ticket_description(detail);
    let transcript = ticket
        .transcript_id
        .as_ref()
        .map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url));
    let wellbeing = wellbeing
        .filter(|status| status.enabled && status.is_team_member)
        .map(|_| Transfer {
            closes: status != "CLOSED",
        });
    let rename = detail
        .channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .filter(|_| detail.mode.as_deref() != Some("DM"))
        .map(|_| detail.channel_name.clone().unwrap_or_default());

    Side {
        name,
        handle,
        avatar,
        assignee,
        may_assign: is_active,
        priorities: PRIORITIES
            .into_iter()
            .map(|(value, label)| Choice {
                value: value.to_string(),
                label: text(label),
                is_on: value == priority,
            })
            .collect(),
        tags: tags
            .iter()
            .map(|tag| Tag {
                tag: tag.clone(),
                label: text_with("th_remove_tag", &[("tag", tag)]),
            })
            .collect(),
        tags_json: serde_json::to_string(tags).unwrap_or_else(|_| "[]".into()),
        known_tags: known_tags
            .into_iter()
            .filter(|tag| !tags.contains(tag))
            .collect(),
        opened: ticket.created_at.map(|at| {
            (
                text_with(
                    "tkt2_ago",
                    &[("time", &span((Utc::now() - at).num_milliseconds()))],
                ),
                date_and_time(&at, zone),
            )
        }),
        deadlines,
        kind: ticket
            .ticket_type_label
            .clone()
            .filter(|label| !label.is_empty()),
        channel: detail.channel_name.clone().filter(|name| !name.is_empty()),
        mode: detail
            .mode
            .as_deref()
            .filter(|mode| *mode != "CHANNEL")
            .map(|mode| match mode {
                "DM" => text("e1_tickets_mode_dm"),
                "THREAD" => text("e1_tickets_mode_thread"),
                other => other.to_string(),
            }),
        is_long: description
            .as_ref()
            .is_some_and(|text| text.chars().count() > LONG),
        description,
        wellbeing,
        pins: pins.map(|lists| {
            let pins = format!("{}/pins", written_at(visit, &ticket.id));
            lists.pins_sent(&ticket.id, &pins, DEEDS)
        }),
        transcript,
        rename,
        member: member_of(
            visit,
            reader,
            zone,
            user_id,
            &ticket.username,
            &ticket.id,
            case,
            summary,
            others,
            list,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn member_of(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    user_id: &str,
    fallback: &str,
    current: &str,
    case: Option<MemberCase>,
    summary: Option<SummaryAnswer>,
    others: Option<ListAnswer>,
    list: &str,
) -> Member {
    let guild = visit.guild_id();
    let case = case.unwrap_or_default();
    let profile = case.profile.as_ref();
    let name = profile
        .and_then(|profile| {
            [
                profile.display_name.as_deref(),
                profile.global_name.as_deref(),
                profile.username.as_deref(),
            ]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
        })
        .map(str::to_string)
        .or_else(|| (!fallback.is_empty()).then(|| fallback.to_string()))
        .unwrap_or_else(|| text("mb_member_fallback"));
    let banner = profile
        .and_then(|profile| profile.banner_url.clone())
        .filter(|url| url.starts_with(DISCORD_IMAGES));
    let color = profile
        .and_then(|profile| profile.accent_color)
        .map(|color| format!("#{color:06x}"))
        .unwrap_or_else(|| "var(--primary-color)".to_string());
    let day_of =
        |at: Option<DateTime<Utc>>| at.map_or_else(|| "—".to_string(), |at| full_day(&at, zone));
    let sanctions: Vec<&Sanction> = case
        .sanctions
        .iter()
        .filter(|sanction| sanction.archived_at.is_none())
        .collect();
    let record = (!sanctions.is_empty()).then(|| {
        let mut counts = [0i64; 4];
        for sanction in &sanctions {
            let at = match sanction.kind.as_str() {
                "WARN" => 0,
                "TIMEOUT" => 1,
                "KICK" => 2,
                _ => 3,
            };
            counts[at] += 1;
        }
        Record {
            counts: counts
                .into_iter()
                .zip(["tmp_warn", "tmp_timeout", "tmp_kick", "tmp_ban"])
                .map(|(count, label)| (count, text(label)))
                .collect(),
            recent: sanctions
                .iter()
                .take(3)
                .map(|sanction| {
                    let label = match sanction.kind.as_str() {
                        "WARN" => text("tmp_warn"),
                        "TIMEOUT" => text("tmp_timeout"),
                        "KICK" => text("tmp_kick"),
                        "TEMP_BAN" | "BAN" | "SOFTBAN" => text("tmp_ban"),
                        other => other.to_string(),
                    };
                    (label, day_of(sanction.created_at), sanction.reason.clone())
                })
                .collect(),
        }
    });
    let summary = summary.map(|answer| answer.summary);
    let others = others
        .map(|answer| answer.tickets)
        .unwrap_or_default()
        .into_iter()
        .filter(|other| other.id != current)
        .take(OTHERS)
        .map(|other| {
            let is_active = matches!(other.status.as_str(), "OPEN" | "CLAIMED");
            let transcript = (!is_active)
                .then_some(other.transcript_id.as_ref())
                .flatten()
                .map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url));
            Other {
                title: [other.reason.as_deref(), other.ticket_type_label.as_deref()]
                    .into_iter()
                    .flatten()
                    .find(|part| !part.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("@{}", other.username)),
                status: status_label(&other.status),
                is_active,
                date: other
                    .created_at
                    .map(|at| short_day(at.with_timezone(zone).date_naive()))
                    .unwrap_or_default(),
                opens_new: transcript.is_some(),
                action: text(if transcript.is_some() {
                    "tkt2_transcript"
                } else {
                    "tkt2_open"
                }),
                link: transcript.unwrap_or_else(|| {
                    let separator = if list.contains('?') { '&' } else { '?' };
                    format!("{list}{separator}ticket={}", other.id)
                }),
            }
        })
        .collect();
    let roles_shown = case
        .roles
        .iter()
        .take(ROLES_SHOWN)
        .map(|role| {
            let color = role
                .color
                .clone()
                .filter(|color| !color.is_empty() && color != "#000000")
                .unwrap_or_else(|| "var(--outline-variant)".to_string());
            (role.name.clone(), color)
        })
        .collect();
    Member {
        banner,
        color,
        avatar: profile
            .and_then(|profile| profile.avatar_url.clone())
            .filter(|url| url.starts_with(DISCORD_IMAGES))
            .unwrap_or_else(|| default_avatar(user_id)),
        has_left: profile.is_some_and(|profile| !profile.is_on_server),
        grade: profile
            .and_then(|profile| profile.staff_grade.clone())
            .filter(|grade| !grade.is_empty()),
        name,
        tag: case.server_tag.map(|tag| ServerTag {
            sheet: server_sheet(guild, &tag.guild_id),
            badge_url: tag.badge_url.filter(|url| url.starts_with(DISCORD_IMAGES)),
            ..tag
        }),
        boost: case
            .boost
            .and_then(|boost| boost.boosting_since)
            .map(BoostBadge::since),
        handle: {
            let account = profile
                .and_then(|profile| profile.username.clone())
                .unwrap_or_else(|| user_id.to_string());
            match profile
                .and_then(|profile| profile.pronouns.as_deref())
                .filter(|pronouns| !pronouns.is_empty())
            {
                Some(pronouns) => format!("@{account} · {pronouns}"),
                None => format!("@{account}"),
            }
        },
        signals: summary
            .as_ref()
            .map(|summary| {
                summary
                    .signals
                    .iter()
                    .take(4)
                    .map(|signal| {
                        let tone = match signal.tone.as_str() {
                            "danger" => "danger",
                            "warning" => "warning",
                            _ => "info",
                        };
                        (signal.label.clone(), tone.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
        joined: day_of(profile.and_then(|profile| profile.guild_joined_at)),
        created: day_of(profile.and_then(|profile| profile.account_created_at)),
        roles_title: text_with("mp_roles", &[("count", &case.roles.len().to_string())]),
        roles: roles_shown,
        more_roles: (case.roles.len() > ROLES_SHOWN)
            .then(|| format!("+{}", case.roles.len() - ROLES_SHOWN)),
        record,
        support: summary.as_ref().map(|summary| {
            (
                text_with(
                    "tmp_tickets",
                    &[("count", &summary.support.tickets.to_string())],
                ),
                summary.support.average_rating.map(|rating| {
                    text_with("mp_tickets_rating", &[("rating", &format!("{rating}"))])
                }),
            )
        }),
        others,
        note: profile
            .and_then(|profile| profile.moderator_note.clone())
            .filter(|note| !note.is_empty()),
        file: reader
            .sees_members
            .then(|| link_to(guild, &format!("/members/{user_id}"))),
    }
}

/// The description typed when it was opened, which the bot keeps in the detail.
fn ticket_description(detail: &Detail) -> Option<String> {
    detail
        .description
        .clone()
        .filter(|description| !description.trim().is_empty())
}

fn describe(clock: &Clock) -> (String, &'static str) {
    if clock.status == "met" {
        return (text("th_sla_met"), "ok");
    }
    if let Some(done) = clock.completed_at {
        let late = span((done - clock.due_at).num_milliseconds());
        return (text_with("th_sla_late", &[("time", &late)]), "bad");
    }
    let left = (clock.due_at - Utc::now()).num_milliseconds();
    if left < 0 {
        return (text_with("th_sla_overdue", &[("time", &span(left))]), "bad");
    }
    let tone = if clock.status == "at_risk" {
        "warn"
    } else {
        ""
    };
    (text_with("th_sla_left", &[("time", &span(left))]), tone)
}

/// `5 min`, `3 h`, `2 j`, as `TicketProperties` writes it.
fn span(milliseconds: i64) -> String {
    let minutes = (milliseconds.abs() as f64 / 60_000.0).round() as i64;
    if minutes < 60 {
        return text_with("th_min", &[("count", &minutes.max(1).to_string())]);
    }
    let hours = (minutes as f64 / 60.0).round() as i64;
    if hours < 48 {
        text_with("th_hours", &[("count", &hours.to_string())])
    } else {
        text_with(
            "th_days",
            &[("count", &((hours as f64 / 24.0).round() as i64).to_string())],
        )
    }
}

/// How long a line has waited, as `TicketInboxList` writes it.
fn age(at: Option<DateTime<Utc>>) -> String {
    let Some(at) = at else {
        return String::new();
    };
    let minutes = (((Utc::now() - at).num_milliseconds() as f64) / 60_000.0)
        .round()
        .max(0.0) as i64;
    if minutes < 1 {
        return text("th_now");
    }
    if minutes < 60 {
        return text_with("th_min", &[("count", &minutes.to_string())]);
    }
    let hours = (minutes as f64 / 60.0).round() as i64;
    if hours < 48 {
        text_with("th_hours", &[("count", &hours.to_string())])
    } else {
        text_with(
            "th_days",
            &[("count", &((hours as f64 / 24.0).round() as i64).to_string())],
        )
    }
}

fn is_breached(row: &Row) -> bool {
    row.sla.as_ref().and_then(|sla| sla.worst.as_deref()) == Some("breached")
}

fn counted_tickets(count: usize) -> String {
    let key = if count == 1 {
        "tkt2_count_one"
    } else {
        "tkt2_count_other"
    };
    text_with(key, &[("count", &count.to_string())])
}

pub fn status_label(status: &str) -> String {
    let key = match status {
        "PENDING" => "e1_tickets_status_pending",
        "QUEUED" => "e1_tickets_status_queued",
        "OPEN" => "e1_tickets_status_open",
        "CLAIMED" => "e1_tickets_status_claimed",
        "CLOSED" => "e1_tickets_status_closed",
        "ARCHIVED" => "e1_tickets_status_archived",
        "REJECTED" => "e1_tickets_status_rejected",
        "ORPHANED" => "e1_tickets_status_orphaned",
        other => return other.to_string(),
    };
    text(key)
}

/// The colour of a status, the same for its dot, its pill and its badge.
fn tone_of(status: &str) -> &'static str {
    match status {
        "OPEN" => "ok",
        "CLAIMED" => "warn",
        "PENDING" | "QUEUED" => "info",
        "CLOSED" | "REJECTED" => "bad",
        "ORPHANED" => "lost",
        _ => "off",
    }
}

fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}

fn default_avatar(id: &str) -> String {
    let index = id.parse::<u64>().map_or(0, |id| (id >> 22) % 6);
    format!("{DISCORD_IMAGES}embed/avatars/{index}.png")
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

/// `21 déc. 2026`, or `Dec 21, 2026`.
fn full_day(at: &DateTime<Utc>, zone: &Tz) -> String {
    let date = at.with_timezone(zone).date_naive();
    let shown = short_day(date);
    if shown
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_digit())
    {
        format!("{shown} {}", date.format("%Y"))
    } else {
        format!("{shown}, {}", date.format("%Y"))
    }
}

/// `déc. 2026`, or `Dec 2026`.
fn month_and_year(at: &DateTime<Utc>, zone: &Tz) -> String {
    let date = at.with_timezone(zone).date_naive();
    let shown = short_day(date);
    let month = if shown
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_digit())
    {
        shown
            .split_once(' ')
            .map_or(shown.as_str(), |(_, month)| month)
    } else {
        shown
            .split_once(' ')
            .map_or(shown.as_str(), |(month, _)| month)
    };
    format!("{month} {}", date.format("%Y"))
}
