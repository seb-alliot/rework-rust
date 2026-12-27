//! `/admin/shards`: how the servers are spread over the shards of Discord, and
//! what restarts them, as `admin/Shards.svelte`.
use runique::prelude::*;

use administration_frame::{
    console::Console,
    durations::uptime,
    figures::{NOTHING, Tile, ZONE},
    visit::Visit,
};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::LocalDate,
    translated_texts::{Texts, number, text, text_with},
};

const TEMPLATE: &str = "pages/administration/shards.html";
const PATH: &str = "/admin/shards";
const API: &str = "/api/admin/shards";
const FIXED: &str = "fixed";
/// From which latency on a shard is slow, then too slow, in milliseconds.
const SLOW: i64 = 130;
const TOO_SLOW: i64 = 250;
/// The lowest bar still seen, in percents.
const LOWEST: f64 = 6.0;

const TEXTS: &[&str] = &[
    "ashd_config_saved",
    "ashd_restart_all",
    "cns_actions",
    "cns_col_members",
    "cns_col_shard",
    "cns_col_state",
    "cns_shd_apply",
    "cns_shd_auto",
    "cns_shd_col_ping",
    "cns_shd_col_uptime",
    "cns_shd_config",
    "cns_shd_count",
    "cns_shd_count_auto",
    "cns_shd_count_ph",
    "cns_shd_fixed",
    "cns_shd_mode",
    "cns_shd_none",
    "cns_shd_none_about",
    "cns_shd_refresh",
    "cns_shd_restart",
    "cns_shd_restart_all",
    "cns_shd_restart_all_question",
    "cns_shd_restart_all_yes",
    "cns_shd_spread",
    "cns_space_servers",
];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Answer {
    config: Config,
    shards: Vec<Shard>,
    online_shard_count: usize,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Config {
    /// `auto` or `fixed`.
    mode: String,
    shard_count: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shard {
    shard_id: i64,
    /// `online`, `starting`, `restarting` or `offline`.
    status: String,
    guild_count: i64,
    member_count: i64,
    ping: i64,
    /// In seconds.
    uptime: f64,
    ready_at: Option<DateTime<Utc>>,
}

/// What `pages/administration/shards.html` shows.
#[derive(Serialize)]
struct ShardsPage {
    failure: Option<String>,
    tiles: Vec<Tile>,
    is_fixed: bool,
    /// Empty when Discord decides.
    count: String,
    rows: Vec<Row>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Row {
    id: i64,
    status: String,
    tone: &'static str,
    /// On its way to be online.
    is_moving: bool,
    ready: LocalDate,
    servers: String,
    members: String,
    ping: String,
    ping_tone: &'static str,
    uptime: String,
    /// Of the fullest shard, in percents.
    height: f64,
    /// What its bar is about.
    said: String,
    question: String,
    restarted: String,
}

pub async fn shards(visit: Visit) -> Response {
    let (answer, failure) = match visit.ask_bot_or_say::<Answer>(API).await {
        Ok(answer) => (answer, None),
        Err(why) => (Answer::default(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_shd_desc"));
    let fullest = answer.shards.iter().map(|shard| shard.guild_count).max();
    let fullest = fullest.unwrap_or_default();
    let page = ShardsPage {
        tiles: tiles(&answer, failure.is_none()),
        failure,
        is_fixed: answer.config.mode == FIXED,
        count: answer
            .config
            .shard_count
            .filter(|count| *count > 0)
            .map(|count| count.to_string())
            .unwrap_or_default(),
        rows: answer
            .shards
            .into_iter()
            .map(|shard| Row::of(shard, fullest))
            .collect(),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "shards", &page).await
}

/// Before its first answer from Discord, a shard says `-1`.
fn measured(ping: i64) -> Option<i64> {
    Some(ping).filter(|ping| *ping >= 0)
}

fn ping_tone(ping: Option<i64>) -> &'static str {
    let Some(ping) = ping else {
        return "info";
    };
    if ping > TOO_SLOW {
        "danger"
    } else if ping > SLOW {
        "warning"
    } else {
        "success"
    }
}

fn milliseconds(ping: Option<i64>) -> String {
    ping.map_or_else(
        || NOTHING.to_string(),
        |ping| text_with("cns_ms", &[("n", &number(ping))]),
    )
}

fn tiles(answer: &Answer, is_read: bool) -> Vec<Tile> {
    let is_fixed = answer.config.mode == FIXED;
    let known = answer.shards.len();
    let wanted = answer.config.shard_count.filter(|_| is_fixed);
    let wanted = wanted.unwrap_or(known);
    let online = answer.online_shard_count;
    let pings: Vec<i64> = answer
        .shards
        .iter()
        .filter_map(|shard| measured(shard.ping))
        .collect();
    let total: i64 = pings.iter().sum();
    let ping = (!pings.is_empty()).then(|| (total as f64 / pings.len() as f64).round() as i64);
    let tile = |label: &str, value: String, hint: String, icon, tone| Tile {
        label: text(label),
        value: if is_read { value } else { NOTHING.to_string() },
        hint,
        icon,
        tone,
        spark: None,
        href: "",
    };
    let mode = text(if is_fixed {
        "cns_shd_mode_is_fixed"
    } else {
        "cns_shd_mode_is_auto"
    });
    vec![
        tile(
            "cns_shd_shards",
            number(wanted as i64),
            mode,
            "zap",
            "primary",
        ),
        tile(
            "cns_shd_online",
            format!("{online}/{wanted}"),
            String::new(),
            "check-circle",
            if online == wanted {
                "success"
            } else {
                "danger"
            },
        ),
        tile(
            "cns_shd_ping",
            milliseconds(ping),
            String::new(),
            "activity",
            ping_tone(ping),
        ),
    ]
}

impl Row {
    fn of(shard: Shard, fullest: i64) -> Self {
        let (status, tone) = match shard.status.as_str() {
            "online" => ("cns_shd_online", "success"),
            "starting" => ("cns_shd_starting", "warning"),
            "restarting" => ("cns_shd_restarting", "info"),
            _ => ("cns_shd_offline", "danger"),
        };
        let id = shard.shard_id.to_string();
        let servers = number(shard.guild_count);
        Self {
            id: shard.shard_id,
            status: text(status),
            tone,
            is_moving: matches!(shard.status.as_str(), "starting" | "restarting"),
            ready: match &shard.ready_at {
                Some(date) => LocalDate::exact_time(
                    date,
                    date.with_timezone(&ZONE).format("%H:%M:%S").to_string(),
                ),
                None => LocalDate::said(NOTHING.to_string()),
            },
            members: number(shard.member_count),
            ping: milliseconds(measured(shard.ping)),
            ping_tone: ping_tone(measured(shard.ping)),
            uptime: uptime(shard.uptime as i64),
            height: (shard.guild_count as f64 / fullest.max(1) as f64 * 100.0).max(LOWEST),
            said: text_with("cns_shd_bar", &[("id", &id), ("n", &servers)]),
            servers,
            question: text_with("cns_shd_restart_question", &[("id", &id)]),
            restarted: text_with("ashd_restarted", &[("id", &id)]),
        }
    }
}
