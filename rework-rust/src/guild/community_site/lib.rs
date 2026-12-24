//! `/api/site-admin/{guild_id}`: the website of a server, as its staff and
//! its writers see it.
//!
//! Here is what the bot's memory isn't needed for: the site with the list of
//! its pages, a page and its past versions, the images, the comments, the
//! visits, and the card each staff member writes for the team page. Every
//! other write waits for the agent that may hold the site (the bot keeps that
//! lock in its memory) or empties what the bot keeps of the site: they stay
//! with the bot.
//!
//! `/api/site/{site_id}/report` is the one thing a visitor of the site
//! writes here, and `/api/site/redirect` leads the dashboard's older public
//! pages to it.
pub mod comments;
pub mod formulaires;
pub mod images;
pub mod old_addresses;
pub mod pages;
pub mod reports;
mod rights;
mod routes;
pub mod staff_profile;
pub mod state;
pub mod visits;

pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::prelude::*;

pub use self::rights::SiteMember;
use base::common::web::response::Failure;
pub use base::common::writing::format::is_row_id;

/// The pages read these refusals by their code.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::Refused(status, json!({ "error": code }))
}

fn forbidden() -> Failure {
    refused(StatusCode::FORBIDDEN, "forbidden")
}
