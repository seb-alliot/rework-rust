//! The key an AI assistant connects to the server with: what it may do is picked first.
//! The key itself is only in the answer of `writes/mcp_key.rs`, shown once.
use runique::prelude::*;

use super::SentField;
use crate::{PATH, screen_frame::Frame, server_content::server_name};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use dashboard_frame::visit::member_visit::Visit;
use guild_mcp_keys::formulaires::NewKey;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/mcp.html";
/// What `NewKey` takes: a server may have a longer name.
const LONGEST_NAME: usize = 64;

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_recommended",
    "obx_skip",
    "onb_mcp_create",
    "onb_mcp_creating",
    "onb_mcp_example_1",
    "onb_mcp_lead",
    "onb_mcp_preview_answer",
    "onb_mcp_scope_label",
    "onb_mcp_title",
];

/// What `steps/mcp.js` says.
const SAID: &[&str] = &["onb_mcp_copy_failed", "onb_mcp_key_create_failed"];

const USUAL_SCOPE: &str = "read";

/// What a key may do: its key, its icon and its permissions.
const SCOPES: [(&str, &str, &str); 3] = [
    (
        USUAL_SCOPE,
        "eye",
        "READ_STATS,READ_MEMBERS,READ_ANALYTICS,READ_COMMUNITY,READ_TICKETS,READ_ECONOMY",
    ),
    (
        "moderate",
        "shield",
        "READ_STATS,READ_MEMBERS,READ_ANALYTICS,READ_COMMUNITY,READ_TICKETS,READ_ECONOMY,\
         READ_SANCTIONS,READ_MODERATION,READ_STAFF,WRITE_SANCTIONS,WRITE_TICKETS",
    ),
    (
        "full",
        "command",
        "READ_STATS,READ_MEMBERS,READ_SANCTIONS,READ_STAFF,READ_TICKETS,READ_COMMUNITY,\
         READ_ECONOMY,READ_MODERATION,READ_ANALYTICS,READ_WORKFLOWS,WRITE_SANCTIONS,\
         WRITE_MESSAGES,WRITE_TICKETS,WRITE_COMMUNITY,WRITE_MEMBERS,WRITE_WORKFLOWS,\
         READ_SITE,WRITE_SITE",
    ),
];

#[derive(Serialize)]
struct McpScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    scopes: Vec<Scope>,
    sent: Vec<SentField>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Scope {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

/// What `steps/mcp.js` starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    permissions: HashMap<&'static str, &'static str>,
    usual_scope: &'static str,
}

pub async fn show_mcp(visit: Visit) -> Result<Response, Failure> {
    let server = server_name(visit.guild_id()).await;
    let server = server.unwrap_or_else(|| text("obx_mcp_default_server"));
    let name = format!("Kotbo · {server}");
    let scope = |(key, icon, _): (&'static str, &'static str, &str)| {
        let said = |end: &str| text(&format!("onb_mcp_scope_{key}{end}"));
        Scope {
            key,
            label: said(""),
            pitch: said("_pitch"),
            detail: said("_detail"),
            icon,
        }
    };
    let screen = McpScreen {
        address: link_to(visit.guild_id(), PATH),
        form: NewKey::NAME,
        frame: Frame::of("mcp"),
        scopes: SCOPES.into_iter().map(scope).collect(),
        sent: vec![
            SentField::new("name", cut_text(&name, LONGEST_NAME)),
            SentField::new("permissions", ""),
        ],
        choices: Choices {
            permissions: SCOPES
                .into_iter()
                .map(|(key, _, permissions)| (key, permissions))
                .collect(),
            usual_scope: USUAL_SCOPE,
        },
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}
