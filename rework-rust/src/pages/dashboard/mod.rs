//! `/dashboard/{guild_id}`: a server's dashboard in Tera, next to the Svelte
//! one. The pages not written yet open in the Svelte one, on the same server.
mod activity;
pub mod activity_log;
pub mod birthdays;
mod chart;
pub mod channel_health;
pub mod evaluations;
pub mod events;
mod figures;
pub mod home;
pub mod marketplace;
mod measures;
pub mod members;
mod menu;
pub mod modules;
pub mod network;
pub mod notifications;
mod pickers;
pub mod public_pages;
pub mod pulse;
pub mod quests;
pub mod schedules;
pub mod server_filters;
pub mod setup;
mod shell;
pub mod social_networks;
mod steps;
mod texts;
pub mod ticket_reviews;
mod todo;
pub mod updates;
mod visit;

use runique::{
    axum::{http::Uri, response::Redirect},
    prelude::*,
};

use crate::{auth::signed_in::SignedIn, common::response::Failure, user::views::Reachable};

/// Where the member picks or adds a server.
const SERVERS: &str = "/servers";

/// The pages written in Tera, besides the home: the others are the Svelte
/// dashboard's.
const IN_TERA: &[&str] = &[
    "/activity",
    "/birthdays",
    "/birthdays/announcement",
    "/birthdays/members",
    "/birthdays/rewards",
    "/channel-health",
    "/channel-health/alerts",
    "/channel-health/config",
    "/channel-health/overview",
    "/evaluations",
    "/events",
    "/marketplace",
    "/marketplace/history",
    "/members",
    "/modules",
    "/network",
    "/notifications",
    "/public-pages",
    "/pulse",
    "/pulse/predictions",
    "/pulse/sante",
    "/quests",
    "/schedules",
    "/security/filters/servers",
    "/setup",
    "/social-networks",
    "/social-networks/github",
    "/social-networks/huggingface",
    "/social-networks/twitch",
    "/ticket-reviews",
    "/updates",
];

/// `/dashboard`: the first server the member may open.
pub async fn first_server(
    Extension(engine): Extension<AEngine>,
    uri: Uri,
    member: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let SignedIn(session) = match member {
        Ok(member) => member,
        Err(refusal) => return Ok(turned_away(refusal, &uri)),
    };
    let reachable = Reachable::ask(&engine.db, &session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, &session).await?;
    let target = guilds
        .first()
        .map_or_else(|| SERVERS.to_string(), |guild| home_of(guild.id));
    Ok(Redirect::to(&target).into_response())
}

/// The gates answer the API in JSON: in a page, a visitor signs in and comes
/// back, a member without access picks another server.
fn turned_away(refusal: Response, uri: &Uri) -> Response {
    match refusal.status() {
        StatusCode::UNAUTHORIZED => {
            Redirect::to(&format!("/api/auth/discord/login?returnTo={}", uri.path()))
                .into_response()
        }
        StatusCode::FORBIDDEN => Redirect::to(SERVERS).into_response(),
        _ => refusal,
    }
}

fn home_of(guild_id: &str) -> String {
    format!("/dashboard/{guild_id}")
}

/// The address of the dashboard's page `path` for a server.
fn link_to(guild_id: &str, path: &str) -> String {
    let page = path.split(['?', '#']).next().unwrap_or(path);
    if page == "/" {
        return home_of(guild_id);
    }
    if IN_TERA.contains(&page) {
        return format!("{}{path}", home_of(guild_id));
    }
    svelte_page(guild_id, path)
}

/// The page `path` in the Svelte dashboard, which `?guild=` opens on a server.
fn svelte_page(guild_id: &str, path: &str) -> String {
    let (page, anchor) = match path.split_once('#') {
        Some((page, anchor)) => (page, format!("#{anchor}")),
        None => (path, String::new()),
    };
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}guild={guild_id}{anchor}")
}
