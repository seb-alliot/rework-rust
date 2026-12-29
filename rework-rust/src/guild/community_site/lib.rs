//! `/api/site-admin/{guild_id}`: the website of a server, as its staff and
//! its writers see it.
//!
//! Here is what the bot isn't needed for: the site with the list of its pages, a page with
//! its draft and its past versions, the images, the comments, the visits, the votes, the
//! card each staff member writes for the team page, and the gallery of templates. What
//! announces on Discord, reads its channels or draws an image stays with the bot, as does an
//! image sent in AVIF. A write waits for the agent that may hold the site (`agent_lock`).
//!
//! `/api/site/{site_id}`: what the script of the site asks for its visitors
//! (`visitors`): the comments of an article, the forum, a report.
//! `/api/site/redirect` leads the dashboard's older public pages to the site.
mod activity;
mod agent_lock;
pub mod comments;
mod document;
pub mod formulaires;
pub mod forum;
mod free_images;
pub mod images;
pub mod old_addresses;
pub mod own_sites;
pub mod page_comments;
pub mod page_writing;
pub mod pages;
mod previews;
mod public_copy;
mod relayed_messages;
pub mod reports;
mod rights;
mod routes;
mod sent_fields;
mod site_html;
mod site_modules;
pub mod staff_profile;
pub mod state;
pub mod templates;
pub mod ticket_conversation;
mod ticket_opening;
pub mod visitors;
pub mod visits;
pub mod votes;

pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::prelude::*;

pub use self::rights::SiteMember;
use base_web::response::Failure;
pub use base_writing::format::is_row_id;

/// The pages read these refusals by their code.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::Refused(status, json!({ "error": code }))
}

fn forbidden() -> Failure {
    refused(StatusCode::FORBIDDEN, "forbidden")
}
