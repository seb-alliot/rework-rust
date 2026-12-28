//! `/dashboard/{guild_id}/security/sanctions/evidence`: the proofs added to the report
//! being written, from the windows and the button of
//! `templates/components/sanctions/evidence/`. Each answer names the links to add, which
//! `report_form/proofs.js` writes in the report: nothing is kept before it is sent.
mod files;
mod messages;
mod transcripts;

use runique::prelude::{serde_json::json, *};

use super::PATH;
use tools::{forms::htmx_forms::telling_script, page::page_links::link_to};

pub use files::{add_file, remove_file};
pub use messages::{find_messages, transcribe_messages};
pub use transcripts::find_transcripts;

/// The event `report_form/proofs.js` listens to.
const PROOFS: &str = "kotbo:proofs";

/// Where the proofs of the server `guild_id` are asked, from any page.
pub(super) fn address(guild_id: &str) -> String {
    format!("{}/evidence", link_to(guild_id, PATH))
}

/// `fragment`, with the `links` to add to the report.
fn adding(fragment: Response, links: &[String]) -> Response {
    telling_script(fragment, None, PROOFS, &json!({ "links": links }))
}
