//! `/admin/wrapped`: the tools that try the Wrapped of the year, as
//! `admin/Wrapped.svelte`: making one, reading it as it was made, its lock on a
//! server, and playing it as its member would. `wrapped.js` does what the bot is
//! asked for.
mod announcement;

use runique::prelude::*;

use self::announcement::Announcement;
use super::{console::Console, figures::ZONE, visit::Visit};
use crate::{
    administration::wrapped as snapshots,
    common::format::is_discord_id,
    pages::{
        dashboard::shared::{
            form_choices::{Choice, SelectOption},
            local_dates::{LocalDate, Written},
            route_answers::{query_in, read_long_answer_or_say},
            translated_texts::{Texts, decimal, number, text, text_with, texts},
        },
        my_wrapped::{OWN_SAID, OWN_TEXTS},
        public_pages::wrapped as stories,
    },
};

const TEMPLATE: &str = "pages/administration/wrapped.html";
const PATH: &str = "/admin/wrapped";
const NOTHING: &str = "—";
const KILOBYTE: i64 = 1024;
/// The Wrapped there are, the first one picked at first, and their names.
const KINDS: [(&str, &str); 4] = [
    ("member", "cns_wrp_member"),
    ("server", "cns_col_server"),
    ("global", "cns_wrp_global"),
    ("staff", "cns_wrp_staff"),
];

const TEXTS: &[&str] = &[
    "cns_col_server",
    "cns_refresh",
    "cns_wrp_announce",
    "cns_wrp_announce_about",
    "cns_wrp_announce_clear",
    "cns_wrp_announce_run",
    "cns_wrp_announce_send",
    "cns_wrp_announce_test",
    "cns_wrp_announced",
    "cns_wrp_announced_none",
    "cns_wrp_as_of",
    "cns_wrp_channel",
    "cns_wrp_channel_ph",
    "cns_wrp_close",
    "cns_wrp_col_computed",
    "cns_wrp_col_date",
    "cns_wrp_col_frozen",
    "cns_wrp_col_length",
    "cns_wrp_col_reason",
    "cns_wrp_col_route",
    "cns_wrp_col_size",
    "cns_wrp_col_status",
    "cns_wrp_col_tries",
    "cns_wrp_col_type",
    "cns_wrp_failed",
    "cns_wrp_freeze",
    "cns_wrp_full",
    "cns_wrp_gaps_none",
    "cns_wrp_generate",
    "cns_wrp_generations",
    "cns_wrp_generations_about",
    "cns_wrp_generations_label",
    "cns_wrp_generations_none",
    "cns_wrp_json_label",
    "cns_wrp_launch_day",
    "cns_wrp_lock",
    "cns_wrp_lock_about",
    "cns_wrp_locked",
    "cns_wrp_member_id",
    "cns_wrp_member_ph",
    "cns_wrp_open",
    "cns_wrp_open_all",
    "cns_wrp_open_confirm",
    "cns_wrp_open_question",
    "cns_wrp_opening",
    "cns_wrp_override",
    "cns_wrp_preview",
    "cns_wrp_purge",
    "cns_wrp_purge_confirm",
    "cns_wrp_purge_question",
    "cns_wrp_raw",
    "cns_wrp_raw_about",
    "cns_wrp_raw_title",
    "cns_wrp_reset",
    "cns_wrp_server_ph",
    "cns_wrp_since_opened",
    "cns_wrp_small",
    "cns_wrp_state_failed",
    "cns_wrp_target",
    "cns_wrp_target_about",
    "cns_wrp_type_label",
    "cns_wrp_window_closed",
    "cns_wrp_window_open",
    "wr_admin_lock_closed",
    "wr_admin_lock_open",
    "wr_admin_lock_reset",
];

/// What `wrapped.js` says.
const WORDS: &[&str] = &[
    "adm_announce_already",
    "adm_announce_failed",
    "adm_announce_outside_window",
    "adm_announce_pending",
    "adm_announce_sent",
    "adm_announce_skipped",
    "adm_announce_summary",
    "cns_col_server",
    "cns_wrp_ask_clear",
    "cns_wrp_ask_clear_about",
    "cns_wrp_ask_clear_confirm",
    "cns_wrp_ask_run",
    "cns_wrp_ask_run_about",
    "cns_wrp_ask_run_confirm",
    "cns_wrp_ask_send",
    "cns_wrp_ask_send_about",
    "cns_wrp_ask_send_confirm",
    "cns_wrp_ask_test",
    "cns_wrp_ask_test_about",
    "cns_wrp_ask_test_confirm",
    "cns_wrp_bytes",
    "cns_wrp_did",
    "cns_wrp_did_clear",
    "cns_wrp_did_run",
    "cns_wrp_did_send",
    "cns_wrp_did_test",
    "cns_wrp_dropped",
    "cns_wrp_entries",
    "cns_wrp_full",
    "cns_wrp_gap",
    "cns_wrp_gaps",
    "cns_wrp_global",
    "cns_wrp_kilobytes",
    "cns_wrp_made",
    "cns_wrp_member",
    "cns_wrp_small",
    "cns_wrp_staff",
    "wr_admin_generated",
];

/// `?guild=`: the server the tools work on.
#[derive(Deserialize)]
pub struct Asked {
    guild: Option<String>,
}

/// Every server the bot is on.
#[derive(Deserialize)]
struct Servers {
    guilds: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    public_from: DateTime<Utc>,
    public_open: bool,
    freeze_after: DateTime<Utc>,
    guild_override: Option<bool>,
    generations: Vec<Generation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Generation {
    kind: String,
    user_id: Option<String>,
    route: String,
    computed_at: DateTime<Utc>,
    frozen_at: Option<DateTime<Utc>>,
    duration_ms: Option<i64>,
    size_bytes: i64,
}

/// What `pages/administration/wrapped.html` shows, named `wrapped` as the import
/// map expects.
#[derive(Serialize)]
struct WrappedPage {
    /// As it was asked for: it may not be an id.
    guild: String,
    /// Whether it is one, which most of the tools need.
    has_server: bool,
    /// Empty when the bot doesn't list them: the id is typed in.
    servers: Vec<Choice>,
    user_id: String,
    kinds: Vec<SelectOption>,
    /// Why there is neither lock nor list.
    failure: Option<String>,
    lock: Option<Lock>,
    purged: String,
    generations: Vec<Row>,
    /// `None` without a server.
    announcement: Option<Announcement>,
    /// For the modules that play a Wrapped.
    said: Texts,
    words: Texts,
    text: Texts,
}

#[derive(Serialize)]
struct Lock {
    is_open: bool,
    opens: LocalDate,
    freezes: LocalDate,
    /// What was decided for this server alone.
    exception: String,
}

#[derive(Serialize)]
struct Row {
    kind: String,
    user_id: Option<String>,
    is_small: bool,
    computed: LocalDate,
    length: String,
    size: String,
    frozen: LocalDate,
}

pub async fn wrapped(Query(asked): Query<Asked>, visit: Visit) -> Response {
    // The list only helps: an id can be typed in.
    let servers = visit.ask_bot::<Servers>("/api/admin/guilds").await;
    let servers = servers.map(|answer| answer.guilds).unwrap_or_default();
    let guild = asked
        .guild
        .filter(|guild| !guild.is_empty())
        .or_else(|| servers.first().map(|server| server.id.clone()))
        .unwrap_or_default();
    let has_server = is_discord_id(&guild);
    let status = async {
        let address = if has_server {
            format!("{PATH}?guildId={guild}")
        } else {
            PATH.to_string()
        };
        snapshots::read_status(visit.engine(), visit.admin(), query_in(&address)?).await
    };
    let (status, announcement) = tokio::join!(read_long_answer_or_say::<Status>(status), async {
        if has_server {
            Some(Announcement::read(&visit).await)
        } else {
            None
        }
    });
    let (status, failure) = match status {
        Ok(status) => (Some(status), None),
        Err(why) => (None, Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_wrp_desc"));
    let mut said = texts(stories::SAID);
    said.extend(texts(OWN_SAID));
    let mut shown = texts(stories::TEXTS);
    shown.extend(texts(OWN_TEXTS));
    shown.extend(texts(TEXTS));

    let page = WrappedPage {
        has_server,
        servers: with_asked(servers, &guild),
        guild,
        user_id: visit.session.user_id.clone(),
        kinds: KINDS
            .iter()
            .map(|(kind, name)| SelectOption::of(kind, name, *kind == KINDS[0].0))
            .collect(),
        failure,
        lock: status.as_ref().map(Lock::of),
        purged: text_with("wr_admin_purged", &[("n", "{deleted}")]),
        generations: status
            .map(|status| status.generations.into_iter().map(Row::of).collect())
            .unwrap_or_default(),
        announcement,
        said,
        words: texts(WORDS),
        text: shown,
    };
    visit.show(TEMPLATE, &console, "wrapped", &page).await
}

/// `servers` with the one asked for when the bot left it: the tools work on it.
fn with_asked(mut servers: Vec<Choice>, guild: &str) -> Vec<Choice> {
    let is_listed = servers.iter().any(|server| server.id == guild);
    if !servers.is_empty() && !is_listed {
        servers.push(Choice {
            id: guild.to_string(),
            name: text("cns_server_unknown"),
        });
    }
    servers
}

fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Moment, &ZONE)
}

fn size(bytes: i64) -> String {
    if bytes > KILOBYTE {
        let count = decimal(bytes as f64 / KILOBYTE as f64, 1);
        text_with("cns_wrp_kilobytes", &[("n", &count)])
    } else {
        text_with("cns_wrp_bytes", &[("n", &number(bytes))])
    }
}

impl Lock {
    fn of(status: &Status) -> Self {
        Self {
            is_open: status.public_open,
            opens: moment(&status.public_from),
            freezes: moment(&status.freeze_after),
            exception: text(match status.guild_override {
                None => "cns_wrp_override_none",
                Some(true) => "cns_wrp_override_open",
                Some(false) => "cns_wrp_override_closed",
            }),
        }
    }
}

impl Row {
    fn of(made: Generation) -> Self {
        let name = KINDS.iter().find(|(kind, _)| *kind == made.kind);
        Self {
            kind: name.map_or(made.kind.clone(), |(_, name)| text(name)),
            user_id: made.user_id,
            is_small: made.route == "small",
            computed: moment(&made.computed_at),
            length: made.duration_ms.map_or_else(
                || NOTHING.to_string(),
                |length| text_with("cns_milliseconds", &[("n", &number(length))]),
            ),
            size: size(made.size_bytes),
            frozen: LocalDate::or(
                made.frozen_at.as_ref(),
                Written::Moment,
                &ZONE,
                "cns_wrp_nothing",
            ),
        }
    }
}
