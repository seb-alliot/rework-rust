//! `/admin/servers`: every server the bot is on, searched, filtered and sorted
//! by `servers.js`. `?open=` shows one beside the list, with what an
//! administrator does to it.
mod answer;
mod panel;
mod writes;

use runique::prelude::*;

use self::{
    answer::{Progress, Server, Servers, Stats},
    panel::Panel,
};
use administration_frame::{
    console::Console,
    figures::{NOTHING, Tile, day, discord_image},
    visit::Visit,
};
use tools::{
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        local_dates::LocalDate,
        translated_texts::{Texts, decimal, number, text, text_with},
    },
};

pub use writes::{invite, leave, reconcile, reopen_template, rescan, resync, skip_setup};

const TEMPLATE: &str = "pages/administration/servers.html";
const PATH: &str = "/admin/servers";
/// How often the page is read again, in seconds: a collection says nothing as it
/// goes on.
const REFRESH: u32 = 30;
const REFRESH_WHILE_COLLECTING: u32 = 5;
const KILOBYTE: f64 = 1024.0;
const SIZES: [&str; 4] = [
    "cns_kilobytes",
    "cns_megabytes",
    "cns_gigabytes",
    "cns_terabytes",
];

const TEXTS: &[&str] = &[
    "cns_actions",
    "cns_col_added",
    "cns_col_members",
    "cns_col_plan",
    "cns_col_server",
    "cns_col_shard",
    "cns_col_state",
    "cns_col_storage",
    "cns_collection",
    "cns_collection_failed",
    "cns_filter_all",
    "cns_filter_collecting",
    "cns_filter_failed",
    "cns_filters_label",
    "cns_invite_create",
    "cns_leave",
    "cns_leave_confirm",
    "cns_onboarding",
    "cns_panel_open",
    "cns_plan_and_setup",
    "cns_reconcile",
    "cns_rescan",
    "cns_resync",
    "cns_resync_confirm",
    "cns_result_many",
    "cns_result_one",
    "cns_search_clear",
    "cns_servers_none",
    "cns_servers_none_desc",
    "cns_servers_search",
    "cns_skip",
    "cns_skip_confirm",
    "cns_storage",
    "cns_template_confirm",
    "cns_template_reopen",
    "common_close",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    /// What the list is searched for at first.
    q: Option<String>,
    /// The server shown beside the list.
    open: Option<String>,
}

/// What `pages/administration/servers.html` shows.
#[derive(Serialize)]
struct ServersPage {
    /// Why there is no list.
    failure: Option<String>,
    search: String,
    tiles: Vec<Tile>,
    all_count: String,
    collecting_count: String,
    failed_count: String,
    /// The largest first.
    rows: Vec<Row>,
    panel: Option<Panel>,
    refresh: u32,
    text: &'static Texts,
}

/// A server, with what the script sorts it by.
#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    icon: Option<String>,
    plan: String,
    plan_tone: &'static str,
    is_collecting: bool,
    has_failed: bool,
    progress: Option<Progress>,
    members: String,
    member_count: i64,
    storage: String,
    storage_bytes: f64,
    shard: i64,
    joined: LocalDate,
    joined_at: i64,
    opens: String,
}

pub async fn servers(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let (servers, stats) = tokio::join!(
        visit.ask_bot_or_say::<Servers>("/api/admin/guilds"),
        visit.ask_bot::<Stats>("/api/admin/stats"),
    );
    let console = Console::of(&visit.session, PATH).described(text("cns_servers_desc"));
    let page = ServersPage::of(servers, stats.as_ref(), asked);
    visit.show(TEMPLATE, &console, "servers", &page).await
}

impl ServersPage {
    fn of(servers: Result<Servers, String>, stats: Option<&Stats>, asked: Asked) -> Self {
        let (mut servers, failure) = match servers {
            Ok(answer) => (answer.guilds, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        servers.sort_by_key(|server| std::cmp::Reverse(server.member_count));
        let count =
            |kept: fn(&Server) -> bool| servers.iter().filter(|server| kept(server)).count() as i64;
        let collecting = count(Server::is_collecting);
        let opened = asked.open.as_deref();
        Self {
            failure,
            search: asked.q.unwrap_or_default(),
            tiles: tiles(servers.len() as i64, collecting, stats),
            all_count: number(servers.len() as i64),
            collecting_count: number(collecting),
            failed_count: number(count(Server::has_failed)),
            panel: servers
                .iter()
                .find(|server| Some(server.id.as_str()) == opened)
                .map(Panel::of),
            rows: servers.into_iter().map(Row::of).collect(),
            refresh: if collecting > 0 {
                REFRESH_WHILE_COLLECTING
            } else {
                REFRESH
            },
            text: kept_texts(TEXTS),
        }
    }
}

fn tiles(count: i64, collecting: i64, stats: Option<&Stats>) -> Vec<Tile> {
    let tile = |label: &str, value: String, icon: &'static str, tone: &'static str| Tile {
        label: text(label),
        value,
        hint: String::new(),
        icon,
        tone,
        spark: None,
        href: "",
    };
    vec![
        tile("cns_space_servers", number(count), "server", "primary"),
        Tile {
            hint: text("cns_tile_collecting_hint"),
            ..tile(
                "cns_tile_collecting",
                number(collecting),
                "refresh-cw",
                if collecting > 0 { "info" } else { "neutral" },
            )
        },
        tile(
            "cns_tile_all_members",
            stats.map_or_else(|| NOTHING.to_string(), |stats| number(stats.user_count)),
            "users",
            "info",
        ),
    ]
}

impl Row {
    fn of(server: Server) -> Self {
        Self {
            icon: discord_image(server.icon.as_deref()),
            plan: server.plan_name().to_string(),
            plan_tone: server.plan_tone(),
            is_collecting: server.is_collecting(),
            has_failed: server.has_failed(),
            progress: server.progress(),
            members: number(server.member_count),
            member_count: server.member_count,
            storage: size(server.storage()),
            storage_bytes: server.storage(),
            shard: server.shard_id,
            joined: day(server.joined_at.as_ref()),
            joined_at: server
                .joined_at
                .map(|joined| joined.timestamp_millis())
                .unwrap_or_default(),
            opens: format!("{PATH}{}", query_of(&[("open", &server.id)])),
            id: server.id,
            name: server.name,
        }
    }
}

/// `820 o`, `1,2 Mo` or `45 Mo`.
fn size(bytes: f64) -> String {
    if bytes < KILOBYTE {
        return text_with("cns_bytes", &[("n", &number(bytes as i64))]);
    }
    let mut value = bytes / KILOBYTE;
    let mut unit = 0;
    while value >= KILOBYTE && unit < SIZES.len() - 1 {
        value /= KILOBYTE;
        unit += 1;
    }
    let digits = if value < 10.0 { 1 } else { 0 };
    text_with(SIZES[unit], &[("n", &decimal(value, digits))])
}
