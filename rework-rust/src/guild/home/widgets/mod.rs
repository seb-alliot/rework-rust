//! `GET /api/dashboard/guilds/{guild_id}/home-widgets?sections=a,b`: what the
//! blocks of the home page show, all of them without `sections`.
//!
//! A section closed to the member is left out rather than refused: the page
//! asks for all its blocks at once. So is one that can't be read. What the
//! server shares is kept under the bot's own keys.
mod community;
mod gatherings;
mod measures;
mod own_tasks;
mod server_state;

use std::{fmt::Display, time::Duration};

use runique::chrono::TimeDelta;
use runique::{
    axum::http::request::Parts,
    prelude::{
        serde_json::{self, Map, Value},
        *,
    },
};
use sea_query::{Asterisk, Func, FunctionCall};

use base_bot::relay::read_from_bot;
use base_database::db::now;
use base_redis::shared_with_bot::{keep, kept_as};
use base_web::response::Failure;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const KEPT_SECONDS: u64 = 30;
/// What « lately » means here.
const WINDOW_DAYS: i64 = 7;
/// The rows a block lists.
const MOST_LISTED: u64 = 5;
/// How long the page waits for the state of the bot.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// The state of the bot itself, which it alone knows.
const HOSTING: &str = "hosting";
/// What belongs to the reader, never kept with what the server shares.
const OWN_TASKS: &str = "myTasks";

/// Every section, with the one of the dashboard it repeats: who can't open it
/// doesn't read it here either.
const SECTIONS: [(&str, Option<&str>); 14] = [
    ("leveling", Some("leveling")),
    ("invites", Some("members")),
    ("economy", Some("economy")),
    ("tickets", Some("tickets")),
    ("events", Some("events")),
    ("polls", Some("polls")),
    ("serverInfo", None),
    ("quickGuide", None),
    (HOSTING, None),
    ("pulse", Some("analytics")),
    ("shield", Some("raid_protection")),
    (OWN_TASKS, Some("doing_lists")),
    ("boosts", Some("members")),
    ("climate", Some("analytics")),
];

#[derive(Deserialize)]
pub struct Asked {
    sections: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
    parts: Parts,
) -> Result<Response, Failure> {
    let rights = Sections::of_any_module(&engine.db, &member).await?;
    let is_admin = member.access.can_manage_settings();
    let is_asked = |name: &str| {
        asked
            .sections
            .as_deref()
            .is_none_or(|sections| sections.split(',').any(|section| section.trim() == name))
    };
    let open: Vec<&'static str> = SECTIONS
        .iter()
        .filter(|(name, _)| is_asked(name))
        .filter(|(_, section)| is_admin || section.is_none_or(|section| !rights.hides(section)))
        .map(|(name, _)| *name)
        .collect();
    let shared: Vec<&'static str> = open
        .iter()
        .copied()
        .filter(|name| ![HOSTING, OWN_TASKS].contains(name))
        .collect();

    let data_id = data_server(&engine.db, &member.guild_id).await;
    let reading = Reading {
        engine: &engine,
        guild_id: &member.guild_id,
        data_id: &data_id,
        since: now() - TimeDelta::days(WINDOW_DAYS),
    };
    let (mut widgets, hosting, own_tasks) = tokio::join!(
        of_server(&reading, &shared),
        widget_if_open(&open, HOSTING, hosting_widget(&parts, &member.guild_id)),
        widget_if_open(
            &open,
            OWN_TASKS,
            own_tasks::read(&reading, &member.session.user_id)
        ),
    );
    widgets.extend(hosting.into_iter().chain(own_tasks));
    widgets.insert("windowDays".to_string(), WINDOW_DAYS.into());
    Ok(Json(widgets).into_response())
}

/// What every section is read with.
struct Reading<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    /// The server whose community data this one shares.
    data_id: &'a str,
    /// When « lately » starts.
    since: NaiveDateTime,
}

type Section<T> = Result<T, DbErr>;

fn count() -> FunctionCall {
    Func::count(Expr::col(Asterisk))
}

/// The section `name` when it is among those `open`, and can be read.
async fn widget_if_open<T: Serialize, E: Display>(
    open: &[&'static str],
    name: &'static str,
    read: impl Future<Output = Result<T, E>>,
) -> Option<(String, Value)> {
    if !open.contains(&name) {
        return None;
    }
    let unreadable = |error: &dyn Display| {
        tracing::error!(%error, section = name, "bloc de l'accueil illisible");
    };
    let section = read.await.inspect_err(|error| unreadable(error)).ok()?;
    let section = serde_json::to_value(section).inspect_err(|error| unreadable(error));
    Some((name.to_string(), section.ok()?))
}

/// The sections everybody shares, together under a single key.
async fn of_server(reading: &Reading<'_>, open: &[&'static str]) -> Map<String, Value> {
    if open.is_empty() {
        return Map::new();
    }
    let key = format!("guild:{}:home-widgets:{}", reading.guild_id, open.join(","));
    if let Some(kept) = kept_as(reading.engine, &key).await {
        return kept;
    }
    let of_community: [Option<(String, Value)>; 6] = tokio::join!(
        widget_if_open(open, "leveling", community::leveling(reading)),
        widget_if_open(open, "invites", community::invites(reading)),
        widget_if_open(open, "economy", community::economy(reading)),
        widget_if_open(open, "tickets", community::tickets(reading)),
        widget_if_open(open, "events", gatherings::events(reading)),
        widget_if_open(open, "polls", gatherings::polls(reading)),
    )
    .into();
    let of_server: [Option<(String, Value)>; 6] = tokio::join!(
        widget_if_open(open, "serverInfo", server_state::server_info(reading)),
        widget_if_open(open, "quickGuide", server_state::quick_guide(reading)),
        widget_if_open(open, "pulse", measures::pulse(reading)),
        widget_if_open(open, "shield", server_state::shield(reading)),
        widget_if_open(open, "boosts", measures::boosts(reading)),
        widget_if_open(open, "climate", measures::climate(reading)),
    )
    .into();
    let widgets: Map<String, Value> = of_community
        .into_iter()
        .chain(of_server)
        .flatten()
        .collect();
    // A section missing is asked for again at the next reading.
    if widgets.len() == open.len() {
        keep(reading.engine, &key, &widgets, KEPT_SECONDS).await;
    }
    widgets
}

/// The processor, memory, latency and uptime of the bot, from the bot.
async fn hosting_widget(parts: &Parts, guild_id: &str) -> Result<Value, StatusCode> {
    let path = format!("/api/dashboard/guilds/{guild_id}/home-widgets?sections={HOSTING}");
    let answer = tokio::time::timeout(LONGEST_WAIT, read_from_bot::<Value>(parts, &path)).await;
    let mut widgets = answer.map_err(|_| StatusCode::GATEWAY_TIMEOUT)??;
    match widgets.get_mut(HOSTING) {
        Some(state) => Ok(state.take()),
        None => Err(StatusCode::BAD_GATEWAY),
    }
}

/// The share of `whole` that `part` is, in whole percents; `None` of nothing.
fn percent(part: i64, whole: i64) -> Option<i64> {
    if whole <= 0 {
        return None;
    }
    let share = (part as f64 / whole as f64 * 100.0 + 0.5).floor();
    Some((share as i64).clamp(0, 100))
}
